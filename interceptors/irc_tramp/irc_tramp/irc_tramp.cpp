#include <stdio.h>
#include <string.h>
#include <math.h>
#include "pico/stdlib.h"
#include "hardware/pio.h"
#include "tramp_uart.pio.h"
#include "telemetry.h"
#include "decode_control.h"

// Decode is switched on/off at runtime by the orchestrator (see decode_control.h):
// The relay always forwards transparently, and when in decode mode, valid Tramp frames relayed in either direction are also reported over the binary telemetry link.
//
// Forwarding is byte-level cut-through:
// Each byte is clocked onto the far wire the instant it is received, and the frame is decoded only after it has been fully forwarded.
// That yields a constant ~1-byte insertion delay, independent of the 16-byte frame length, instead of the ~16-byte delay of store-and-forward.
// Because bytes leave before the CRC is seen, this path is observe-only:
// It cannot CRC-gate or rewrite frames.
// Any injecting/altering Tramp path would need store-and-forward.

// Human-readable logging.
// Leave DEBUG=false for normal use:
// The USB-CDC link carries the binary control/telemetry protocol, and text would corrupt it.
#define DEBUG false

#if DEBUG
  #define DBG(...) printf(__VA_ARGS__)
#else
  #define DBG(...) ((void)0)
#endif

// Runtime mode (passthrough/decode/attack), driven by orchestrator control frames.
static control_t g_ctrl;

// Wiring
#define PIN_FC      2
#define PIN_VTX     3
#define TRAMP_BAUD  9600

// Tramp frame
#define TRAMP_LEN   16
#define TRAMP_SYNC  0x0F
#define BYTE_US     ((10 * 1000000) / TRAMP_BAUD)   // ~1042 us for one 8N1 byte
#define VTX_REPLY_TIMEOUT_MS  50

typedef union {
    uint8_t raw[TRAMP_LEN];
    struct __attribute__((packed)) { uint8_t sync, cmd, payload[12], crc, reserved; };
} tramp_frame_t;

static uint8_t tramp_crc(const tramp_frame_t *f) {   // BF trampCrc(): sum [1..13]
    uint8_t c = 0;
    for (int i = 1; i <= 13; i++) c += f->raw[i];
    return c;
}

// PIO state machines (all four in pio0)
static PIO  pio = pio0;
static uint sm_fc_tx, sm_fc_rx, sm_vtx_tx, sm_vtx_rx;
static uint offset_rx;

static inline uint8_t rx_byte(uint sm) { return (uint8_t)(pio_sm_get_blocking(pio, sm) >> 24); }
static inline void    tx_byte(uint sm, uint8_t b) { pio_sm_put_blocking(pio, sm, b); }

static void rx_rearm(uint rx_sm) {
    pio_sm_set_enabled(pio, rx_sm, false);
    pio_sm_clear_fifos(pio, rx_sm);
    pio_sm_restart(pio, rx_sm);
    pio_sm_exec(pio, rx_sm, pio_encode_jmp(offset_rx));
    pio_sm_set_enabled(pio, rx_sm, true);
}

static void log_frame(const char *tag, const tramp_frame_t *f) {
#if DEBUG && !DECODE
    bool ok = (f->crc == tramp_crc(f));
    printf("%s cmd=0x%02X('%c') crc=%s |", tag,
           f->cmd, (f->cmd >= 32 && f->cmd < 127) ? f->cmd : '.', ok ? "ok" : "BAD");
    for (int i = 0; i < TRAMP_LEN; i++) printf(" %02X", f->raw[i]);
    printf("\n");
#else
    (void)tag;
    (void)f;
#endif
}

// Per-interceptor telemetry frame counter.
// A received frame and its tampered copy share the same seq so the orchestrator can pair them (see telemetry.h).
static uint16_t tramp_seq = 0;

// Emits a Tramp telemetry frame tagged with `stage`/`seq`.
static void tramp_emit(uint8_t stage, uint16_t seq, uint16_t freq, uint16_t power, uint16_t temp) {
    uint8_t out[TELEM_HEADER_LEN + 6];
    uint8_t n = telem_put_header(out, stage, seq);
    n += telem_put_u16(&out[n], freq);
    n += telem_put_u16(&out[n], power);
    n += telem_put_u16(&out[n], temp);
    telemetry_send(TELEM_TYPE_IRC_TRAMP, out, n);
}

// Emits the commanded value from an FC->VTX set-frequency ('F') / set-power ('P') frame, tagged with `stage`/`seq`.
// Used to compare golden vs tampered under attack.
static void tramp_emit_cmd(uint8_t stage, uint16_t seq, const tramp_frame_t *f) {
    if (f->cmd != 'F' && f->cmd != 'P') return;
    uint16_t val = (uint16_t)(f->payload[0] | (f->payload[1] << 8));
    tramp_emit(stage, seq, f->cmd == 'F' ? val : 0, f->cmd == 'P' ? val : 0, 0);
}

// Reports the VTX state carried by a Tramp frame to the orchestrator.
// The 'v' (query settings) reply carries the configured frequency/power.
// The 's' (status) reply carries the measured temperature.
// Latest values are cached so each emitted frame is fully populated.
static void tramp_decode(const tramp_frame_t *f) {
    if (g_ctrl.mode != CTRL_MODE_DECODE) return; // only report in decode mode

    static uint16_t freq = 0, power = 0, temp = 0;
    if (f->crc != tramp_crc(f)) return;

    if (f->cmd == 'v') {
        freq = (uint16_t)(f->payload[0] | (f->payload[1] << 8));
        power = (uint16_t)(f->payload[2] | (f->payload[3] << 8));
    } else if (f->cmd == 's') {
        temp = (uint16_t)(f->payload[6] | (f->payload[7] << 8));
    } else {
        return;
    }

    tramp_emit(STAGE_RECEIVED, tramp_seq++, freq, power, temp);
}

// Cut-through relay of one 16-byte Tramp frame. 
// Forwards each byte from `in_rx_sm`'s wire onto `out_tx_sm`'s wire the instant it arrives, instead of buffering the whole frame first.
// The frame is copied into *f as it streams past so the caller can decode it after the forward finishes.
//
// `out_rx_sm` is the RX SM sharing the outgoing wire; it is held disabled while we drive that wire so we never sample our own echo.
// Returns false (having possibly forwarded a partial frame) if the source stalls before 16 bytes.
static bool relay_frame(uint in_rx_sm, uint out_tx_sm, uint out_rx_sm,
                        tramp_frame_t *f, uint32_t timeout_ms) {
    absolute_time_t deadline = make_timeout_time_ms(timeout_ms);
    pio_sm_set_enabled(pio, out_rx_sm, false);   // keep the outgoing wire's RX quiet

    // Align to the frame: Forward nothing until SYNC.
    // Only this first byte is "waited on"; every later byte is relayed immediately, so the whole frame is never buffered ahead of TX.
    for (;;) {
        while (pio_sm_is_rx_fifo_empty(pio, in_rx_sm)) {
            if (time_reached(deadline)) return false;
            tight_loop_contents();
        }
        uint8_t b = rx_byte(in_rx_sm);
        if (b == TRAMP_SYNC) { f->raw[0] = b; tx_byte(out_tx_sm, b); break; }
    }

    for (int i = 1; i < TRAMP_LEN; i++) {
        while (pio_sm_is_rx_fifo_empty(pio, in_rx_sm)) {
            if (time_reached(deadline)) return false;   // partial frame already out
            tight_loop_contents();
        }
        uint8_t b = rx_byte(in_rx_sm);
        tx_byte(out_tx_sm, b);      // relay first...
        f->raw[i] = b;              // ...then stash for the post-forward decode
    }

    // Let the last byte physically leave the wire before the caller turns around.
    while (!pio_sm_is_tx_fifo_empty(pio, out_tx_sm)) tight_loop_contents();
    sleep_us(BYTE_US);
    return true;
}

// Self-test.
// One echo cycle: Drive each test byte out of `tx_sm` and read it back on `rx_sm` (same wire = echo).
// Fills `detail` with a compact per-byte verdict:
//   "NN:P"  echoed correctly     "NN:x"  no echo     "NN:GG"  echoed as 0xGG
// Returns the number of bytes that echoed correctly.
static int selftest_cycle(uint tx_sm, uint rx_sm, char *detail, size_t n) {
    static const uint8_t test[] = { 0x0F, 0x55, 0xAA, 0x72 };
    int pass = 0; size_t off = 0; detail[0] = 0;
    for (unsigned i = 0; i < sizeof(test); i++) {
        rx_rearm(rx_sm);
        sleep_us(50);                       // let RX reach 'wait for start bit'
        tx_byte(tx_sm, test[i]);
        absolute_time_t dl = make_timeout_time_ms(5);
        while (pio_sm_is_rx_fifo_empty(pio, rx_sm) && !time_reached(dl)) tight_loop_contents();

        if (pio_sm_is_rx_fifo_empty(pio, rx_sm)) {
            off += snprintf(detail + off, n - off, " %02X:x", test[i]);        // no echo
        } else {
            uint8_t got = rx_byte(rx_sm);
            if (got == test[i]) { pass++; off += snprintf(detail + off, n - off, " %02X:P", test[i]); }
            else                {        off += snprintf(detail + off, n - off, " %02X:%02X", test[i], got); }
        }
    }
    return pass;
}

// Loop the echo test forever, printing one paced line per cycle plus a running count of bad cycles so intermittent faults are visible during probing.
// Output is DEBUG-gated, so build this bench mode with DEBUG=true, DECODE=false.
static void selftest_continuous(const char *name, uint tx_sm, uint rx_sm) {
    const int total = 4;
    uint32_t cyc = 0, bad = 0;
    DBG("Continuous self-test on %s (probe the wire; watch PASS/FAIL flip)\n", name);
    for (;;) {
        char detail[64];
        int pass = selftest_cycle(tx_sm, rx_sm, detail, sizeof detail);
        if (pass != total) bad++;
        DBG("[%s] #%-5lu%s  = %d/%d %s  (bad %lu)\n",
            name, (unsigned long)++cyc, detail, pass, total,
            pass == total ? "PASS" : "FAIL", (unsigned long)bad);
        (void)cyc; (void)bad;               // silence set-but-unused when DEBUG off
        sleep_ms(250);                      // ~4 cycles/sec, readable
    }
}

// Store-and-forward helpers (attack mode).
// Unlike the cut-through relay, these buffer a whole frame before sending, so it can be dropped or modified.
// Only used while attacking (IRC Tramp is low-rate).
static bool read_frame_sf(uint in_rx, tramp_frame_t *f, uint32_t timeout_ms) {
    absolute_time_t dl = make_timeout_time_ms(timeout_ms);
    for (;;) {
        while (pio_sm_is_rx_fifo_empty(pio, in_rx)) {
            if (time_reached(dl)) return false;
            tight_loop_contents();
        }
        uint8_t b = rx_byte(in_rx);
        if (b == TRAMP_SYNC) { f->raw[0] = b; break; }
    }
    for (int i = 1; i < TRAMP_LEN; i++) {
        while (pio_sm_is_rx_fifo_empty(pio, in_rx)) {
            if (time_reached(dl)) return false;
            tight_loop_contents();
        }
        f->raw[i] = rx_byte(in_rx);
    }
    return true;
}

static void send_frame_sf(uint tx_sm, uint out_rx_sm, const tramp_frame_t *f) {
    pio_sm_set_enabled(pio, out_rx_sm, false); // don't sample our own drive
    for (int i = 0; i < TRAMP_LEN; i++) tx_byte(tx_sm, f->raw[i]);
    while (!pio_sm_is_tx_fifo_empty(pio, tx_sm)) tight_loop_contents();
    sleep_us(BYTE_US);
}

// Apply scale/bias to a Tramp set-frequency ('F') or set-power ('P') command and fix the checksum.
static void tramp_attack_apply(const attack_desc_t *a, tramp_frame_t *f) {
    if (f->cmd != 'F' && f->cmd != 'P') return;
    int v = f->payload[0] | (f->payload[1] << 8);
    if (a->primitive == ATK_SCALE) v = (int)lroundf((float)v * a->factor);
    else if (a->primitive == ATK_BIAS) v = v + a->bias;
    if (v < 0) v = 0;
    if (v > 0xFFFF) v = 0xFFFF;
    f->payload[0] = v & 0xFF;
    f->payload[1] = (v >> 8) & 0xFF;
    f->crc = tramp_crc(f);
}

#define TRAMP_ATTACK_PORT 0

// Relay (cut-through passthrough / decode; store-and-forward attack).
static void relay_loop(void) {
    rx_rearm(sm_fc_rx);            // listen for the FC request; VTX-RX armed later
    tramp_frame_t f;
    uint32_t frame_no = 0, dropped = 0;
    ctrl_mode_t prev = CTRL_MODE_PASSTHROUGH;

    for (;;) {
        ctrl_mode_t mode = control_poll(&g_ctrl);
        if (mode != prev) {
            if (mode == CTRL_MODE_ATTACK) { frame_no = 0; dropped = 0; }
            prev = mode;
        }

        const attack_desc_t *atk =
            (mode == CTRL_MODE_ATTACK) ? control_attack_for_port(&g_ctrl, TRAMP_ATTACK_PORT) : NULL;

        if (atk) {
            // Store-and-forward the FC->VTX command so it can be dropped/modified.
            if (!read_frame_sf(sm_fc_rx, &f, 1000)) { rx_rearm(sm_fc_rx); continue; }
            frame_no++;
            uint16_t seq = tramp_seq++; // shared by this frame's received/tampered emits
            tramp_emit_cmd(STAGE_RECEIVED, seq, &f); // golden (original command)
            bool act = attack_selector_match(atk, frame_no);
            bool drop = false;
            if (act) {
                if (atk->primitive == ATK_DROP) {
                    if (atk->count == 0 || dropped < atk->count) { dropped++; drop = true; }
                } else if (atk->primitive == ATK_DELAY) {
                    sleep_us(atk->delay_us);
                } else {
                    tramp_attack_apply(atk, &f);
                }
            }
            if (!drop) {
                send_frame_sf(sm_vtx_tx, sm_vtx_rx, &f);
                tramp_emit_cmd(STAGE_TAMPERED, seq, &f); // as forwarded (possibly modified)
            }

            // Relay the VTX reply back unchanged.
            rx_rearm(sm_vtx_rx);
            if (read_frame_sf(sm_vtx_rx, &f, VTX_REPLY_TIMEOUT_MS))
                send_frame_sf(sm_fc_tx, sm_fc_rx, &f);
            rx_rearm(sm_fc_rx);
            continue;
        }

        // Passthrough / Decode: Cut-through relay (byte-level, unmodified).
        if (!relay_frame(sm_fc_rx, sm_vtx_tx, sm_vtx_rx, &f, 1000)) {
            rx_rearm(sm_fc_rx);
            continue;
        }
        log_frame("FC ->  ", &f);
        tramp_decode(&f);          // emits only in decode mode

        rx_rearm(sm_vtx_rx);
        if (relay_frame(sm_vtx_rx, sm_fc_tx, sm_fc_rx, &f, VTX_REPLY_TIMEOUT_MS)) {
            log_frame("  <- VTX", &f);
            tramp_decode(&f);
        } else {
            DBG("  <- VTX (no reply within %d ms)\n", VTX_REPLY_TIMEOUT_MS);
        }
        rx_rearm(sm_fc_rx);
    }
}

int main(void) {
    stdio_init_all();
    telemetry_init();                       // Binary CDC link: Disable CRLF translation
    control_init(&g_ctrl, TELEM_TYPE_IRC_TRAMP);
    sleep_ms(2000);                         // Give the USB CDC host time to attach

    uint offset_tx = pio_add_program(pio, &tramp_tx_program);
    offset_rx      = pio_add_program(pio, &tramp_rx_program);

    sm_fc_tx  = pio_claim_unused_sm(pio, true);
    sm_fc_rx  = pio_claim_unused_sm(pio, true);
    sm_vtx_tx = pio_claim_unused_sm(pio, true);
    sm_vtx_rx = pio_claim_unused_sm(pio, true);

    tramp_tx_program_init(pio, sm_fc_tx,  offset_tx, PIN_FC,  TRAMP_BAUD);
    tramp_rx_program_init(pio, sm_fc_rx,  offset_rx, PIN_FC,  TRAMP_BAUD);
    tramp_tx_program_init(pio, sm_vtx_tx, offset_tx, PIN_VTX, TRAMP_BAUD);
    tramp_rx_program_init(pio, sm_vtx_rx, offset_rx, PIN_VTX, TRAMP_BAUD);

    DBG("\nTramp cut-through up: FC=GP%d  VTX=GP%d  %d 8N1\n", PIN_FC, PIN_VTX, TRAMP_BAUD);

    // selftest_continuous("VTX(GP3)", sm_vtx_tx, sm_vtx_rx);   // <-- bench-probe mode; only for testing because I messed up wiring
    relay_loop();                                                // <-- normal passthrough
}
