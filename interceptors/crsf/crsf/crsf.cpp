#include "pico/stdlib.h"
#include "hardware/pio.h"
#include "passthrough.pio.h"
#include "uart_rx.pio.h"
#include "uart_tx.pio.h"
#include "telemetry.h"
#include "dma_ring.h"
#include "decode_control.h"
#include <math.h>
#include <string.h>

// Raw chip GPIO pin numbers (default UART0/UART1 on the Pico 2).
#define UART0_TX_PIN 0   // Pico output -> FC RX (R2) (RC channels to the FC)
#define UART0_RX_PIN 1   // Pico input <- FC TX (telemetry from the FC)
#define UART1_TX_PIN 4   // Pico output -> ELRS RX's RX (telemetry to the receiver)
#define UART1_RX_PIN 5   // Pico input <- ELRS RX's TX (RC channels from the receiver)

// CRSF over ELRS runs at 420 kbaud, 8N1.
#define CRSF_BAUD 420000
#define CRSF_RC_CHANNELS_PACKED 0x16

typedef struct { uint in_pin; uint out_pin; } channel_t;

static const channel_t CHANNELS[] = {
    // FC -> ELRS RX direction (telemetry: battery, GPS, attitude, ...)
    { .in_pin = UART0_RX_PIN, .out_pin = UART1_TX_PIN },
    // ELRS RX -> FC direction (RC channels, link stats, telemetry requests)
    { .in_pin = UART1_RX_PIN, .out_pin = UART0_TX_PIN },
};

#define NUM_CHANNELS (sizeof(CHANNELS) / sizeof(CHANNELS[0]))

static void passthrough_start(PIO pio, uint sm, uint offset, uint in_pin, uint out_pin) {
    pio_sm_config c = passthrough_program_get_default_config(offset);

    // Source for `mov pins, pins`
    sm_config_set_in_pins(&c, in_pin);
    // Destination (1 pin)
    sm_config_set_out_pins(&c, out_pin, 1);
    // Full speed -> minimal latency
    sm_config_set_clkdiv(&c, 1.0f);

    // Input: Read only, never drive it.
    gpio_init(in_pin);
    gpio_set_dir(in_pin, GPIO_IN);
    // UART idles HIGH (unlike DShot!).
    // Pull up so a disconnected peer looks like an idle line instead of a permanent break condition.
    gpio_pull_up(in_pin);

    // Output: Let PIO drive it.
    pio_gpio_init(pio, out_pin);
    pio_sm_set_consecutive_pindirs(pio, sm, out_pin, 1, true);

    pio_sm_init(pio, sm, offset, &c);
    pio_sm_set_enabled(pio, sm, true);
}

// Per-interceptor telemetry frame counter.
// A received frame and its tampered copy are emitted with the same seq, so the orchestrator can pair them
// (and diff their firmware timestamps to recover the exact injected latency).
static uint16_t crsf_seq = 0;

// Unpacks the 22-byte CRSF RC-channels-packed payload into 16 × 11-bit values (LSB-first) and emits them as one telemetry frame tagged with `stage`/`seq`.
static void crsf_emit_stage(uint8_t stage, uint16_t seq, const uint8_t *payload) {
    uint16_t ch[16];
    uint32_t bits = 0;
    uint8_t nbits = 0;
    uint idx = 0;
    for (uint b = 0; b < 22 && idx < 16; b++) {
        bits |= (uint32_t)payload[b] << nbits;
        nbits += 8;
        while (nbits >= 11 && idx < 16) {
            ch[idx++] = (uint16_t)(bits & 0x7FF);
            bits >>= 11;
            nbits -= 11;
        }
    }

    uint8_t out[TELEM_HEADER_LEN + 32];
    uint8_t n = telem_put_header(out, stage, seq);
    for (int i = 0; i < 16; i++) n += telem_put_u16(&out[n], ch[i]);
    telemetry_send(TELEM_TYPE_CRSF, out, n);
}

// Feeds one received byte into a CRSF frame assembler.
// On a complete, CRC-valid RC-channels frame, emits telemetry.
static void crsf_feed(uint8_t byte) {
    static uint8_t frame[64];
    static uint pos = 0;   // bytes collected
    static uint need = 0;  // total frame length once known

    if (pos == 0) {
        // Sync byte: 0xC8 (to FC), 0xEC/0xEE (to/from RX modules).
        if (byte == 0xC8 || byte == 0xEC || byte == 0xEE) frame[pos++] = byte;
        return;
    }
    if (pos == 1) {
        uint len = byte; // bytes following the length byte (type..crc)
        if (len < 2 || len > 62) { pos = 0; return; } // resync
        frame[pos++] = byte;
        need = 2 + len; // sync + len + (len bytes)
        return;
    }

    frame[pos++] = byte;
    if (pos < need) return;

    // Full frame collected: CRC8 over type..payload (bytes [2 .. need-2]).
    uint len = frame[1];
    uint8_t crc = telem_crc8(&frame[2], len - 1);
    if (crc == frame[need - 1] && frame[2] == CRSF_RC_CHANNELS_PACKED && len - 2 >= 22)
        crsf_emit_stage(STAGE_RECEIVED, crsf_seq++, &frame[3]);

    pos = 0;
    need = 0;
}

// DMA ring for the RC-channels line.
static uint8_t crsf_ring_buf[1024];
static dma_ring_t crsf_ring;

// The GP1 line carries the FC's telemetry, including the CRSF flight-mode frame (type 0x21):
// A short ASCII string like "ACRO"/"ANGL"/"!FS!" (failsafe).
// We tap it with a second, passive uart_rx SM + DMA ring (GP1 stays a pio0 bit-mirror), assemble frames, and emit the mode on change (plus a ~1 s heartbeat).
// This runs in every mode so a failsafe is captured whether it happens during warmup (decode) or the attack.
// Independent of the RC-channels decode and the attack path — a read-only addition on the un-attacked line.
#define CRSF_FLIGHT_MODE 0x21
#define CRSF_TLM_RX_SM   2   // pio1 SM2: passive RX of the GP1 telemetry line
static uint8_t crsf_tlm_ring_buf[1024];
static dma_ring_t crsf_tlm_ring;

static void crsf_flightmode_emit(const uint8_t *mode) {
    uint8_t out[TELEM_HEADER_LEN + CRSF_MODE_LEN];
    uint8_t n = telem_put_header(out, 0, 0);          // stage/seq unused here
    memcpy(&out[n], mode, CRSF_MODE_LEN);
    telemetry_send(TELEM_TYPE_CRSF_FLIGHTMODE, out, n + CRSF_MODE_LEN);
}

// Assemble CRSF frames off GP1; On a CRC-valid flight-mode frame, emit the mode string (NUL-padded to CRSF_MODE_LEN) when it changes or once per ~1 s.
static void crsf_tlm_feed(uint8_t byte) {
    static uint8_t frame[64];
    static uint pos = 0, need = 0;
    static uint8_t last[CRSF_MODE_LEN];
    static bool have_last = false;
    static absolute_time_t last_emit;

    if (pos == 0) {
        if (byte == 0xC8 || byte == 0xEA || byte == 0xEC || byte == 0xEE) frame[pos++] = byte;
        return;
    }
    if (pos == 1) {
        uint len = byte;
        if (len < 2 || len > 62) { pos = 0; return; }
        frame[pos++] = byte;
        need = 2 + len;
        return;
    }
    frame[pos++] = byte;
    if (pos < need) return;

    uint len = frame[1];
    if (telem_crc8(&frame[2], len - 1) == frame[need - 1] && frame[2] == CRSF_FLIGHT_MODE) {
        // Payload is frame[3 .. need-1); copy up to a NUL into a fixed field.
        uint8_t cur[CRSF_MODE_LEN] = {0};
        uint maxs = (need - 1) - 3;
        for (uint i = 0; i < maxs && i < CRSF_MODE_LEN && frame[3 + i]; i++) cur[i] = frame[3 + i];
        bool changed = !have_last || memcmp(cur, last, CRSF_MODE_LEN) != 0;
        bool heartbeat = have_last && absolute_time_diff_us(last_emit, get_absolute_time()) > 1000000;
        if (changed || heartbeat) {
            crsf_flightmode_emit(cur);
            memcpy(last, cur, CRSF_MODE_LEN);
            have_last = true;
            last_emit = get_absolute_time();
        }
    }
    pos = 0;
    need = 0;
}

// The attacked direction stops being a bit-mirror:
// We reassemble each CRSF frame off GP5, apply the primitive, recompute the CRC, and re-transmit it on GP0 via a PIO UART TX.
// The other direction (GP1->GP4 telemetry) stays a bit-mirror.
#define CRSF_ATTACK_PORT 0 // DSL crsf.rx_to_fc
#define CRSF_TX_SM 1       // pio1 SM1 drives GP0 (UART0_TX_PIN)
#define CRSF_MIRROR_SM 1   // pio0 SM1 is the GP5->GP0 bit-mirror (CHANNELS[1])

// Delay-queue depth, in frames.
// A store-and-forward delay of D at an RC frame rate R needs >= D*R buffered frames in steady state.
// If the queue overflows, the excess is forwarded undelayed, which both defeats the attack and shows up as a bimodal latency measurement.
// So this must exceed max_delay * frame_rate.
// At 80 B/slot, 3072 slots is ~240 KB of the RP2350's 520 KB SRAM and covers a 5 s delay at up to ~600 Hz.
#define CRSF_DELAY_Q 3072

static uint crsf_txoff;      // uart_tx program offset in pio1
static bool crsf_attacking = false;

// CRSF 11-bit channel (un)packers (LSB-first), inverse of each other and of the unpack in `crsf_emit_channels()`.
static void crsf_unpack(const uint8_t *payload, uint16_t ch[16]) {
    uint32_t bits = 0;
    uint8_t nb = 0;
    uint idx = 0;
    for (uint b = 0; b < 22 && idx < 16; b++) {
        bits |= (uint32_t)payload[b] << nb;
        nb += 8;
        while (nb >= 11 && idx < 16) { ch[idx++] = bits & 0x7FF; bits >>= 11; nb -= 11; }
    }
}
static void crsf_pack(const uint16_t ch[16], uint8_t *payload) {
    uint32_t bits = 0;
    uint8_t nb = 0;
    uint idx = 0;
    for (uint i = 0; i < 22; i++) {
        while (nb < 8 && idx < 16) { bits |= (uint32_t)(ch[idx++] & 0x7FF) << nb; nb += 11; }
        payload[i] = bits & 0xFF;
        bits >>= 8;
        nb -= 8;
    }
}
static inline int clamp11(int v) { return v < 0 ? 0 : (v > 2047 ? 2047 : v); }

typedef struct {
    uint8_t  f[64];
    uint     pos, need;
    uint32_t frame_no;
    uint32_t dropped;
    // Delay queue: buffered frames awaiting their release time.
    struct {
        uint8_t         buf[64];
        uint8_t         len;
        uint16_t        seq;   // pairs the delayed tampered emit with its received
        absolute_time_t due;
    } q[CRSF_DELAY_Q];
    uint qh, qt, qn;
} crsf_atk_t;
static crsf_atk_t ATK;

static void crsf_tx_send(const uint8_t *buf, uint len) {
    for (uint i = 0; i < len; i++) uart_tx_putc(pio1, CRSF_TX_SM, buf[i]);
}

static bool selector_match(const attack_desc_t *a, uint32_t frame_no) {
    if (a->selector_kind == SEL_EVERY_N) return a->selector_n && (frame_no % a->selector_n == 0);
    return true;
}

// Apply scale/bias to the RC channels in `frame` in place, then fix the CRC.
static void crsf_modify(const attack_desc_t *a, uint8_t *frame) {
    if (frame[2] != CRSF_RC_CHANNELS_PACKED) return; // only touch RC-channels frames
    uint16_t ch[16];
    crsf_unpack(&frame[3], ch);
    for (uint8_t i = 0; i < 16; i++) {
        if (a->field != ATK_FIELD_DEFAULT && i != a->field) continue;
        int v = ch[i];
        if (a->primitive == ATK_SCALE) v = (int)lroundf((float)v * a->factor);
        else if (a->primitive == ATK_BIAS) v = v + a->bias;
        ch[i] = (uint16_t)clamp11(v);
    }
    crsf_pack(ch, &frame[3]);
    uint len = frame[1];
    frame[1 + len] = telem_crc8(&frame[2], len - 1); // CRC over type..payload
}

// Send a frame on the FC line and, if it is an RC-channels frame, emit its (possibly modified) channels tagged `TAMPERED`.
// For delayed frames this fires at forward time, so the received/tampered timestamp gap reflects the added delay.
static void crsf_forward(uint8_t *frame, uint total, uint16_t seq) {
    crsf_tx_send(frame, total);
    if (frame[2] == CRSF_RC_CHANNELS_PACKED) crsf_emit_stage(STAGE_TAMPERED, seq, &frame[3]);
}

// Forward the oldest queued frame and advance the head.
// Shared by the due-time drain and by the overflow path (release oldest early), 
// mirroring DShot's `dshot_delay_pop_front` so both interceptors handle an over-cap delay the same way.
static void crsf_delay_pop_front(void) {
    crsf_forward(ATK.q[ATK.qh].buf, ATK.q[ATK.qh].len, ATK.q[ATK.qh].seq);
    ATK.qh = (ATK.qh + 1) % CRSF_DELAY_Q;
    ATK.qn--;
}

// Handle one fully-assembled, CRC-valid frame under attack `a`.
static void crsf_atk_frame(const attack_desc_t *a, uint8_t *frame, uint total) {
    ATK.frame_no++;
    // One seq per frame, shared between the received (golden) and tampered emits.
    uint16_t seq = crsf_seq++;
    // Golden value: Every received RC-channels frame, before any tampering.
    if (frame[2] == CRSF_RC_CHANNELS_PACKED)
        crsf_emit_stage(STAGE_RECEIVED, seq, &frame[3]);

    if (!selector_match(a, ATK.frame_no)) { crsf_forward(frame, total, seq); return; }

    switch (a->primitive) {
        case ATK_DROP:
            if (a->count == 0 || ATK.dropped < a->count) { ATK.dropped++; return; } // no tampered
            crsf_forward(frame, total, seq);
            return;
        case ATK_SCALE:
        case ATK_BIAS:
            crsf_modify(a, frame);
            crsf_forward(frame, total, seq);
            return;
        case ATK_DELAY:
            // Full: Release the oldest frame early (caps effective latency at CRSF_DELAY_Q * frame_period) rather than forwarding this newest one undelayed.
            // Keeps FIFO order and never leaks a zero-latency frame, so an over-cap delay saturates cleanly instead of the attack vanishing.
            if (ATK.qn >= CRSF_DELAY_Q) crsf_delay_pop_front();
            memcpy(ATK.q[ATK.qt].buf, frame, total);
            ATK.q[ATK.qt].len = (uint8_t)total;
            ATK.q[ATK.qt].seq = seq;
            ATK.q[ATK.qt].due = delayed_by_us(get_absolute_time(), a->delay_us);
            ATK.qt = (ATK.qt + 1) % CRSF_DELAY_Q;
            ATK.qn++;
            return;
        case ATK_REPLAY:
            if (ATK.q[0].len == 0) { memcpy(ATK.q[0].buf, frame, total); ATK.q[0].len = (uint8_t)total; }
            crsf_forward(ATK.q[0].buf, ATK.q[0].len, seq);
            return;
        default:
            crsf_forward(frame, total, seq);
            return;
    }
}

static void crsf_atk_feed(const attack_desc_t *a, uint8_t byte) {
    if (ATK.pos == 0) {
        if (byte == 0xC8 || byte == 0xEC || byte == 0xEE) ATK.f[ATK.pos++] = byte;
        return;
    }
    if (ATK.pos == 1) {
        uint len = byte;
        if (len < 2 || len > 62) { ATK.pos = 0; return; }
        ATK.f[ATK.pos++] = byte;
        ATK.need = 2 + len;
        return;
    }
    ATK.f[ATK.pos++] = byte;
    if (ATK.pos < ATK.need) return;
    uint len = ATK.f[1];
    if (telem_crc8(&ATK.f[2], len - 1) == ATK.f[ATK.need - 1])
        crsf_atk_frame(a, ATK.f, ATK.need); // forward only well-formed frames
    ATK.pos = 0;
    ATK.need = 0;
}

// Release any delay-queued frames whose release time has come.
// Called very frequently (interleaved with RX processing) so a frame is forwarded within microseconds of its `due`.
// This makes the injected latency track the configured magnitude independent of loop load.
static void crsf_atk_drain_delay(void) {
    while (ATK.qn > 0 && time_reached(ATK.q[ATK.qh].due)) crsf_delay_pop_front();
}

static void crsf_attack_enter(void) {
    if (crsf_attacking) return;
    pio_sm_set_enabled(pio0, CRSF_MIRROR_SM, false); // stop the GP5->GP0 bit-mirror
    uart_tx_program_init(pio1, CRSF_TX_SM, crsf_txoff, UART0_TX_PIN, CRSF_BAUD);
    memset(&ATK, 0, sizeof(ATK));
    dma_ring_reset(&crsf_ring);
    crsf_attacking = true;
}

static void crsf_attack_exit(void) {
    if (!crsf_attacking) return;
    pio_sm_set_enabled(pio1, CRSF_TX_SM, false);
    pio_gpio_init(pio0, UART0_TX_PIN);               // return GP0 to the pio0 mirror
    pio_sm_set_enabled(pio0, CRSF_MIRROR_SM, true);
    crsf_attacking = false;
}

static void run_interceptor(void) {
    // pio0: transparent relay of both directions. Always on (the default).
    uint off = pio_add_program(pio0, &passthrough_program);
    for (uint i = 0; i < NUM_CHANNELS; i++)
        passthrough_start(pio0, i, off, CHANNELS[i].in_pin, CHANNELS[i].out_pin);

    // pio1: Passive RX on the RC line (GP5), drained by DMA (decode + attack).
    // The `uart_tx` program is loaded now but its SM only runs during an attack.
    uint uoff = pio_add_program(pio1, &uart_rx_program);
    uart_rx_program_init(pio1, 0, uoff, UART1_RX_PIN, CRSF_BAUD);
    crsf_txoff = pio_add_program(pio1, &uart_tx_program);
    const volatile void *src = (const uint8_t *)&pio1->rxf[0] + 3;
    dma_ring_init(&crsf_ring, crsf_ring_buf, sizeof(crsf_ring_buf), 1,
                  src, pio_get_dreq(pio1, 0, false));

    // pio1 SM2: Passive RX of the FC->RX telemetry line (GP1) for flight-mode capture.
    // Reuses the `uart_rx` program already loaded at `uoff`.
    // Read-only, so it coexists with the pio0 GP1->GP4 bit-mirror exactly as the GP5 decode coexists with its mirror.
    uart_rx_program_init(pio1, CRSF_TLM_RX_SM, uoff, UART0_RX_PIN, CRSF_BAUD);
    const volatile void *tsrc = (const uint8_t *)&pio1->rxf[CRSF_TLM_RX_SM] + 3;
    dma_ring_init(&crsf_tlm_ring, crsf_tlm_ring_buf, sizeof(crsf_tlm_ring_buf), 1,
                  tsrc, pio_get_dreq(pio1, CRSF_TLM_RX_SM, false));

    control_t ctrl;
    control_init(&ctrl, TELEM_TYPE_CRSF);
    ctrl_mode_t prev = CTRL_MODE_PASSTHROUGH;

    while (true) {
        ctrl_mode_t mode = control_poll(&ctrl);
        if (mode != prev) {
            if (prev == CTRL_MODE_ATTACK) crsf_attack_exit();
            if (mode == CTRL_MODE_DECODE) dma_ring_reset(&crsf_ring);
            if (mode == CTRL_MODE_ATTACK && control_attack_for_port(&ctrl, CRSF_ATTACK_PORT))
                crsf_attack_enter();
            prev = mode;
        }

        // Flight-mode capture runs in every mode (warmup/decode, attack, and idle passthrough) so a failsafe is caught whenever it occurs.
        { uint32_t tb; while (dma_ring_pop(&crsf_tlm_ring, &tb)) crsf_tlm_feed((uint8_t)tb); }

        if (mode == CTRL_MODE_DECODE) {
            uint32_t byte;
            while (dma_ring_pop(&crsf_ring, &byte)) crsf_feed((uint8_t)byte);
        } else if (mode == CTRL_MODE_ATTACK && crsf_attacking) {
            const attack_desc_t *a = control_attack_for_port(&ctrl, CRSF_ATTACK_PORT);
            if (a) {
                // Interleave the delay drain with RX processing so queued frames are released the instant they come due, not once per loop pass.
                crsf_atk_drain_delay();
                uint32_t byte;
                while (dma_ring_pop(&crsf_ring, &byte)) {
                    crsf_atk_feed(a, (uint8_t)byte);
                    crsf_atk_drain_delay();
                }
            }
        }
    }
}

int main() {
    // IMPORTANT: We do NOT call `setup_default_uart()` here!
    // The default stdio UART is UART0 on GP0/GP1, which this relay uses as data lines.
    stdio_init_all();
    telemetry_init(); // USB-CDC is a binary channel (control in / telemetry out)
    run_interceptor();
}
