// Shared binary framing for the interceptor to orchestrator telemetry link.
//
// NOTE: This **MUST** stay byte-for-byte compatible with the Rust decoder in ../../uavx/crates/persistence/src/frame.rs.
//
// Wire format:
//   [0]      SYNC = 0x7E
//   [1]      TYPE (see TELEM_TYPE_*)
//   [2]      LEN  (payload length, bytes)
//   [3..3+L] PAYLOAD (little-endian fixed fields per type)
//   [3+L]    CRC8 (DVB-S2, poly 0xD5) over TYPE + LEN + PAYLOAD
//
// Frames are emitted over the USB-CDC stdio channel.
// NOTE: In decode mode the CDC is a pure binary link, so CRLF translation MUST be disabled (telemetry_init()).

#pragma once

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "pico/stdlib.h"
#include "pico/stdio_usb.h"
#include "tusb.h"

#define TELEM_SYNC 0x7E

#define TELEM_TYPE_DSHOT     0x01
#define TELEM_TYPE_CRSF      0x02
#define TELEM_TYPE_IRC_TRAMP 0x03
#define TELEM_TYPE_UBX       0x04
// Per-frame DShot event (one motor, one frame) for exact latency verification:
// Payload is the common header + [port:u8][value:u16].
// Distinct from the aggregate `TELEM_TYPE_DSHOT` (all four motors, rate-limited).
#define TELEM_TYPE_DSHOT_FRAME 0x05
// CRSF flight-mode telemetry (FC -> RX direction, CRSF frame type 0x21).
// Payload is the common 7-byte header + a fixed 16-byte, NUL-padded ASCII mode string (e.g. "ACRO", "ANGL", "!FS!" = failsafe).
// Emitted on change (plus a ~1 s heartbeat), so a failsafe transition is captured with a firmware timestamp.
#define TELEM_TYPE_CRSF_FLIGHTMODE 0x11
#define CRSF_MODE_LEN 16

// Identity reply to a host IDENTIFY control command:
// Payload is one byte, the interceptor's kind (reusing the TELEM_TYPE_* value above).
#define TELEM_TYPE_IDENTITY  0x10

// Every interceptor-event payload starts with a fixed 11-byte header:
//   [0]     stage     (STAGE_RECEIVED / STAGE_TAMPERED)
//   [1..3)  seq       (u16 LE) — per-interceptor FRAME counter;
//                     Received and its tampered copy share the same seq, so the orchestrator can pair them (and detect reordering) regardless of arrival order.
//   [3..7)  fw_ts_us  (u32 LE) — the interceptor's microsecond clock at emit time.
//                     Paired `tampered.fw_ts_us` - `received.fw_ts_us` is the exact injected latency, independent of host read timing.
//   [7..11) emit_seq  (u32 LE) — monotonic per-interceptor emit counter, bumped on every built telemetry frame (all types/stages).
//                     A gap in the host-side emit_seq stream = a telemetry frame lost to USB-CDC backpressure, so real wire-drops can be told apart from telemetry loss.
//                     Resets on reboot; u32 so it does not wrap within a run (host-side `difference()` gives gaps).
#define STAGE_RECEIVED 0
#define STAGE_TAMPERED 1
#define TELEM_HEADER_LEN 11

// Writes the common event header (stage + seq + firmware timestamp + emit_seq) and returns its length, so each interceptor appends its type-specific fields after it.
// `emit_seq` is a single per-interceptor counter.
static inline uint8_t telem_put_header(uint8_t *out, uint8_t stage, uint16_t seq) {
    static uint32_t telem_emit_seq = 0;
    out[0] = stage;
    out[1] = (uint8_t)(seq & 0xFF);
    out[2] = (uint8_t)((seq >> 8) & 0xFF);
    uint32_t ts = (uint32_t)to_us_since_boot(get_absolute_time());
    out[3] = (uint8_t)(ts & 0xFF);
    out[4] = (uint8_t)((ts >> 8) & 0xFF);
    out[5] = (uint8_t)((ts >> 16) & 0xFF);
    out[6] = (uint8_t)((ts >> 24) & 0xFF);
    uint32_t e = telem_emit_seq++;
    out[7]  = (uint8_t)(e & 0xFF);
    out[8]  = (uint8_t)((e >> 8) & 0xFF);
    out[9]  = (uint8_t)((e >> 16) & 0xFF);
    out[10] = (uint8_t)((e >> 24) & 0xFF);
    return TELEM_HEADER_LEN;
}

// CRC-8/DVB-S2 (poly 0xD5), identical to the CRSF checksum and the Rust side.
static inline uint8_t telem_crc8(const uint8_t *data, uint32_t len) {
    uint8_t crc = 0;
    for (uint32_t i = 0; i < len; i++) {
        crc ^= data[i];
        for (int b = 0; b < 8; b++)
            crc = (crc & 0x80) ? (uint8_t)((crc << 1) ^ 0xD5) : (uint8_t)(crc << 1);
    }
    return crc;
}

// Call once after stdio_init_all(): Disable CRLF translation so binary payloads containing 0x0A are not corrupted.
static inline void telemetry_init(void) {
    stdio_set_translate_crlf(&stdio_usb, false);
}

// Builds one frame around `payload` and hands it to the USB-CDC host, strictly best-effort and non-blocking:
// The frame is copied into the CDC TX FIFO only if it fits whole, otherwise it is dropped.
// It never calls `tud_task()` / `fflush` on the caller's path — the background USB task (pico_stdio_usb's timer) does the actual transmission.
// This keeps telemetry off the real-time relay/attack loop: A slow or absent host can never stall frame forwarding or the delay queue.
// `len` must be <= 64 to match the decoder's `MAX_PAYLOAD`.
static inline void telemetry_send(uint8_t type, const uint8_t *payload, uint8_t len) {
    uint8_t frame[3 + 64 + 1];
    frame[0] = TELEM_SYNC;
    frame[1] = type;
    frame[2] = len;
    if (len) memcpy(&frame[3], payload, len);
    frame[3 + len] = telem_crc8(&frame[1], (uint32_t)len + 2); // over TYPE+LEN+PAYLOAD
    uint32_t total = (uint32_t)len + 4;
    if (tud_cdc_connected() && tud_cdc_write_available() >= total) {
        tud_cdc_write(frame, total);
        tud_cdc_write_flush(); // queue for TX; the background tud_task sends it
    }
    // else: FIFO full or no host — drop this frame (best-effort telemetry).
}

// Little-endian field writers for building payloads.
static inline uint8_t telem_put_u16(uint8_t *p, uint16_t v) {
    p[0] = (uint8_t)(v & 0xFF);
    p[1] = (uint8_t)((v >> 8) & 0xFF);
    return 2;
}

static inline uint8_t telem_put_i32(uint8_t *p, int32_t v) {
    uint32_t u = (uint32_t)v;
    p[0] = (uint8_t)(u & 0xFF);
    p[1] = (uint8_t)((u >> 8) & 0xFF);
    p[2] = (uint8_t)((u >> 16) & 0xFF);
    p[3] = (uint8_t)((u >> 24) & 0xFF);
    return 4;
}
