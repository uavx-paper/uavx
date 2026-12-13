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
#define UART0_TX_PIN 12   // Drives the GPS RX line
#define UART0_RX_PIN 13   // Reads  the GPS TX line (GPS -> FC, carries NAV-PVT)
#define UART1_TX_PIN 4    // Drives the FC's RX line
#define UART1_RX_PIN 5    // Reads  the FC's TX line

// u-blox default UART rate
#define UBX_BAUD 38400

typedef struct { uint in_pin; uint out_pin; } channel_t;

static const channel_t CHANNELS[] = {
    // GPS -> FC direction
    { .in_pin = UART0_RX_PIN, .out_pin = UART1_TX_PIN },
    // FC -> GPS direction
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

// UBX NAV-PVT (class 0x01, id 0x07): Little-endian field offsets within payload.
#define UBX_NAV 0x01
#define UBX_PVT 0x07
#define PVT_FIX_TYPE 20
#define PVT_NUM_SV   23
#define PVT_LON      24
#define PVT_LAT      28
#define PVT_HEIGHT   32
#define PVT_GSPEED   60

static int32_t rd_i32(const uint8_t *p) {
    return (int32_t)((uint32_t)p[0] | ((uint32_t)p[1] << 8) |
                     ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24));
}

// Per-interceptor telemetry frame counter.
// A received frame and its tampered copy share the same seq so the orchestrator can pair them (see `telemetry.h`).
static uint16_t ubx_seq = 0;

static void ubx_emit_stage(uint8_t stage, uint16_t seq, const uint8_t *pl) {
    uint8_t out[TELEM_HEADER_LEN + 18];
    uint8_t n = telem_put_header(out, stage, seq);
    out[n++] = pl[PVT_FIX_TYPE];
    out[n++] = pl[PVT_NUM_SV];
    n += telem_put_i32(&out[n], rd_i32(&pl[PVT_LON]));
    n += telem_put_i32(&out[n], rd_i32(&pl[PVT_LAT]));
    n += telem_put_i32(&out[n], rd_i32(&pl[PVT_HEIGHT]));
    n += telem_put_i32(&out[n], rd_i32(&pl[PVT_GSPEED]));
    telemetry_send(TELEM_TYPE_UBX, out, n);
}

// Feeds one received byte into a UBX frame assembler with Fletcher checksum.
static void ubx_feed(uint8_t byte) {
    static uint8_t buf[8 + 128];   // header(6) + payload + 2 checksum
    static uint pos = 0;
    static uint16_t len = 0;

    switch (pos) {
        case 0: if (byte == 0xB5) buf[pos++] = byte; return;
        case 1:
            if (byte == 0x62) buf[pos++] = byte; else pos = 0;
            return;
        case 2: case 3: // class, id
            buf[pos++] = byte; return;
        case 4: buf[pos++] = byte; len = byte; return;          // length LSB
        case 5:
            buf[pos++] = byte;
            len |= (uint16_t)byte << 8;                         // length MSB
            if (len > 128) pos = 0;                             // too big, resync
            return;
        default: break;
    }

    buf[pos++] = byte;
    if (pos < (uint)(6 + len + 2)) return;

    // Fletcher-8 over class..payload (bytes [2 .. 6+len-1]).
    uint8_t ck_a = 0, ck_b = 0;
    for (uint i = 2; i < 6 + len; i++) { ck_a += buf[i]; ck_b += ck_a; }
    if (ck_a == buf[6 + len] && ck_b == buf[6 + len + 1] &&
        buf[2] == UBX_NAV && buf[3] == UBX_PVT && len >= 64)
        ubx_emit_stage(STAGE_RECEIVED, ubx_seq++, &buf[6]);

    pos = 0;
    len = 0;
}

// DMA ring for the GPS->FC line (carries NAV-PVT).
static uint8_t ubx_ring_buf[1024];
static dma_ring_t ubx_ring;

#define UBX_ATTACK_PORT 0 // DSL ubx.gps_to_fc
#define UBX_TX_SM 1       // pio1 SM1 drives GP4 (UART1_TX_PIN)
#define UBX_MIRROR_SM 0   // pio0 SM0 mirrors GP13->GP4 (CHANNELS[0])

// Bias/Scale `field` indexes these NAV-PVT i32 payload offsets.
static const uint8_t UBX_FIELD_OFF[4] = {PVT_LON, PVT_LAT, PVT_HEIGHT, PVT_GSPEED};

static uint ubx_txoff;
static bool ubx_attacking = false;

static void wr_i32(uint8_t *p, int32_t v) {
    uint32_t u = (uint32_t)v;
    p[0] = u & 0xFF;
    p[1] = (u >> 8) & 0xFF;
    p[2] = (u >> 16) & 0xFF;
    p[3] = (u >> 24) & 0xFF;
}

typedef struct {
    uint8_t  b[8 + 128];
    uint     pos;
    uint16_t len;
    uint32_t frame_no, dropped;
    struct {
        uint8_t         buf[8 + 128];
        uint16_t        len;
        uint16_t        seq;   // pairs the delayed tampered emit with its received
        absolute_time_t due;
    } q[16];
    uint qh, qt, qn;
} ubx_atk_t;
static ubx_atk_t UA;

static void ubx_tx_send(const uint8_t *buf, uint len) {
    for (uint i = 0; i < len; i++) uart_tx_putc(pio1, UBX_TX_SM, buf[i]);
}

// Recompute the trailing 2-byte Fletcher checksum over class..payload.
static void ubx_fix_checksum(uint8_t *frame, uint16_t len) {
    uint8_t a = 0, b = 0;
    for (uint i = 2; i < 6u + len; i++) { a += frame[i]; b += a; }
    frame[6 + len] = a;
    frame[6 + len + 1] = b;
}

static void ubx_modify(const attack_desc_t *at, uint8_t *frame, uint16_t len) {
    if (!(frame[2] == UBX_NAV && frame[3] == UBX_PVT && len >= 64)) return;
    uint8_t fi = at->field == ATK_FIELD_DEFAULT ? 1 /*lat*/ : at->field;
    if (fi >= 4) return;
    uint8_t *pl = &frame[6];
    int32_t v = rd_i32(&pl[UBX_FIELD_OFF[fi]]);
    if (at->primitive == ATK_SCALE) v = (int32_t)lroundf((float)v * at->factor);
    else if (at->primitive == ATK_BIAS) v = v + at->bias;
    wr_i32(&pl[UBX_FIELD_OFF[fi]], v);
    ubx_fix_checksum(frame, len);
}

static bool ubx_is_navpvt(const uint8_t *frame, uint16_t len) {
    return frame[2] == UBX_NAV && frame[3] == UBX_PVT && len >= 64;
}

// Send a frame on the FC line and, if NAV-PVT, emit its (possibly modified) fields tagged `TAMPERED`.
static void ubx_forward(uint8_t *frame, uint total, uint16_t len, uint16_t seq) {
    ubx_tx_send(frame, total);
    if (ubx_is_navpvt(frame, len)) ubx_emit_stage(STAGE_TAMPERED, seq, &frame[6]);
}

static void ubx_atk_frame(const attack_desc_t *at, uint8_t *frame, uint total, uint16_t len) {
    UA.frame_no++;
    // One seq per frame, shared between the received (golden) and tampered emits.
    uint16_t seq = ubx_seq++;
    // Golden value: Every received NAV-PVT frame, before any tampering.
    if (ubx_is_navpvt(frame, len)) ubx_emit_stage(STAGE_RECEIVED, seq, &frame[6]);

    if (!attack_selector_match(at, UA.frame_no)) { ubx_forward(frame, total, len, seq); return; }

    switch (at->primitive) {
        case ATK_DROP:
            if (at->count == 0 || UA.dropped < at->count) { UA.dropped++; return; } // no tampered
            ubx_forward(frame, total, len, seq);
            return;
        case ATK_SCALE:
        case ATK_BIAS:
            ubx_modify(at, frame, len);
            ubx_forward(frame, total, len, seq);
            return;
        case ATK_DELAY:
            if (UA.qn < 16) {
                memcpy(UA.q[UA.qt].buf, frame, total);
                UA.q[UA.qt].len = (uint16_t)total;
                UA.q[UA.qt].seq = seq;
                UA.q[UA.qt].due = delayed_by_us(get_absolute_time(), at->delay_us);
                UA.qt = (UA.qt + 1) % 16;
                UA.qn++;
            } else {
                ubx_forward(frame, total, len, seq);
            }
            return;
        default:
            ubx_forward(frame, total, len, seq);
            return;
    }
}

static void ubx_atk_feed(const attack_desc_t *at, uint8_t byte) {
    switch (UA.pos) {
        case 0: if (byte == 0xB5) UA.b[UA.pos++] = byte; return;
        case 1: if (byte == 0x62) UA.b[UA.pos++] = byte; else UA.pos = 0; return;
        case 2:
        case 3: UA.b[UA.pos++] = byte; return;
        case 4: UA.b[UA.pos++] = byte; UA.len = byte; return;
        case 5:
            UA.b[UA.pos++] = byte;
            UA.len |= (uint16_t)byte << 8;
            if (UA.len > 128) UA.pos = 0;
            return;
        default: break;
    }
    UA.b[UA.pos++] = byte;
    if (UA.pos < (uint)(6 + UA.len + 2)) return;
    uint8_t a = 0, b = 0;
    for (uint i = 2; i < 6u + UA.len; i++) { a += UA.b[i]; b += a; }
    if (a == UA.b[6 + UA.len] && b == UA.b[6 + UA.len + 1])
        ubx_atk_frame(at, UA.b, 6 + UA.len + 2, UA.len);
    UA.pos = 0;
    UA.len = 0;
}

static void ubx_atk_drain_delay(void) {
    while (UA.qn > 0 && time_reached(UA.q[UA.qh].due)) {
        uint8_t *b = UA.q[UA.qh].buf;
        uint16_t plen = (uint16_t)(b[4] | (b[5] << 8));
        ubx_forward(b, UA.q[UA.qh].len, plen, UA.q[UA.qh].seq);
        UA.qh = (UA.qh + 1) % 16;
        UA.qn--;
    }
}

static void ubx_attack_enter(void) {
    if (ubx_attacking) return;
    pio_sm_set_enabled(pio0, UBX_MIRROR_SM, false);
    uart_tx_program_init(pio1, UBX_TX_SM, ubx_txoff, UART1_TX_PIN, UBX_BAUD);
    memset(&UA, 0, sizeof(UA));
    dma_ring_reset(&ubx_ring);
    ubx_attacking = true;
}

static void ubx_attack_exit(void) {
    if (!ubx_attacking) return;
    pio_sm_set_enabled(pio1, UBX_TX_SM, false);
    pio_gpio_init(pio0, UART1_TX_PIN);
    pio_sm_set_enabled(pio0, UBX_MIRROR_SM, true);
    ubx_attacking = false;
}

static void run_interceptor(void) {
    // pio0: Transparent relay of both directions. Always on (the default).
    uint off = pio_add_program(pio0, &passthrough_program);
    for (uint i = 0; i < NUM_CHANNELS; i++)
        passthrough_start(pio0, i, off, CHANNELS[i].in_pin, CHANNELS[i].out_pin);

    // pio1: Passive RX on the GPS->FC line (GP13); uart_tx loaded for attacks.
    uint uoff = pio_add_program(pio1, &uart_rx_program);
    uart_rx_program_init(pio1, 0, uoff, UART0_RX_PIN, UBX_BAUD);
    ubx_txoff = pio_add_program(pio1, &uart_tx_program);
    const volatile void *src = (const uint8_t *)&pio1->rxf[0] + 3; // byte in RXF[31:24]
    dma_ring_init(&ubx_ring, ubx_ring_buf, sizeof(ubx_ring_buf), 1,
                  src, pio_get_dreq(pio1, 0, false));

    control_t ctrl;
    control_init(&ctrl, TELEM_TYPE_UBX);
    ctrl_mode_t prev = CTRL_MODE_PASSTHROUGH;

    while (true) {
        ctrl_mode_t mode = control_poll(&ctrl);
        if (mode != prev) {
            if (prev == CTRL_MODE_ATTACK) ubx_attack_exit();
            if (mode == CTRL_MODE_DECODE) dma_ring_reset(&ubx_ring);
            if (mode == CTRL_MODE_ATTACK && control_attack_for_port(&ctrl, UBX_ATTACK_PORT))
                ubx_attack_enter();
            prev = mode;
        }

        if (mode == CTRL_MODE_DECODE) {
            uint32_t byte;
            while (dma_ring_pop(&ubx_ring, &byte)) ubx_feed((uint8_t)byte);
        } else if (mode == CTRL_MODE_ATTACK && ubx_attacking) {
            const attack_desc_t *at = control_attack_for_port(&ctrl, UBX_ATTACK_PORT);
            if (at) {
                // Interleave the delay drain with RX so queued frames are released the instant they come due, independent of loop load.
                ubx_atk_drain_delay();
                uint32_t byte;
                while (dma_ring_pop(&ubx_ring, &byte)) {
                    ubx_atk_feed(at, (uint8_t)byte);
                    ubx_atk_drain_delay();
                }
            }
        }
    }
}

int main() {
    // IMPORTANT: Do NOT call `setup_default_uart()` here.
    // The default stdio UART is UART0 on GP0/GP1, which this relay uses as data lines.
    stdio_init_all();
    telemetry_init(); // USB-CDC is a binary channel (control in / telemetry out)
    run_interceptor();
}
