#include "pico/stdlib.h"
#include "hardware/pio.h"
#include "hardware/timer.h"
#include "hardware/uart.h"
#include "hardware/clocks.h"
#include "passthrough.pio.h"
#include "decode_passthrough.pio.h"
#include "dshot_tx.pio.h"
#include "telemetry.h"
#include "dma_ring.h"
#include "decode_control.h"
#include <stdio.h>
#include <math.h>

// DShot600: 600,000 bits/sec
#define DSHOT_KBITRATE 600

// Minimum spacing between emitted telemetry frames (µs) to bound USB/DB load.
#define DSHOT_EMIT_INTERVAL_US 5000

typedef struct { uint fc_in; uint esc_out; } channel_t;

// Define the raw chip GPIO pin numbers.
static const channel_t CHANNELS[] = {
    // Motor mapping is performed according to our internal labeling that appears on the drone frame.
    // The In/Out Pins are not exactly on the opposite side, because I screwed up soldering for one pin... :'-(
    { .fc_in = 13, .esc_out = 17 },   // M1
    { .fc_in = 12, .esc_out = 18 },   // M2
    { .fc_in = 10, .esc_out = 20 },   // M3
    { .fc_in = 11, .esc_out = 19 },   // M4
};

#define NUM_CHANNELS (sizeof(CHANNELS) / sizeof(CHANNELS[0]))

static void passthrough_start(PIO pio, uint sm, uint offset, uint in_pin, uint out_pin) {
    pio_sm_config c = passthrough_program_get_default_config(offset);

    // Source for `mov pins, pins`
    sm_config_set_in_pins(&c, in_pin);
    // Destination (1 pin)
    sm_config_set_out_pins(&c, out_pin, 1); 
    // Set the state machine clock divider (from integer and fractional parts - 16:8) in a state machine configuration.
    // full speed -> minimal latency
    sm_config_set_clkdiv(&c, 1.0f);

    // Initialize the GPIO pin
    gpio_init(in_pin);
    // Read the FC, never drive it
    gpio_set_dir(in_pin, GPIO_IN);
    // Defined idle level if FC absent idle LOW for unidirectional DShot
    gpio_pull_down(in_pin);                   

    // Let PIO drive the ESC pin
    pio_gpio_init(pio, out_pin);              
    pio_sm_set_consecutive_pindirs(pio, sm, out_pin, 1, true);
        
    pio_sm_init(pio, sm, offset, &c);
    pio_sm_set_enabled(pio, sm, true);
}

static void dshot_rx_init(PIO pio, uint sm, uint offset, uint pin, uint kbitrate) {
    pio_sm_config c = dshot_rx_program_get_default_config(offset);

    sm_config_set_in_pins(&c, pin);   // base for `in pins` and `wait pin`
    sm_config_set_jmp_pin(&c, pin);   // pin tested by `jmp pin`

    // MSB-first: shift left; manual push at 16 bits (no autopush).
    sm_config_set_in_shift(&c, /*shift_right=*/false, /*autopush=*/false, /*thresh=*/16);

    // Purely passive: Configure the pad as a plain input, never let PIO drive it.
    // PIO can read any GPIO input regardless of funcsel, so we do NOT pio_gpio_init().
    gpio_init(pin);
    gpio_set_dir(pin, GPIO_IN);
    gpio_pull_down(pin);              // idle LOW if the FC is disconnected

    // PIO clock = CYCLES_PER_BIT * bitrate.
    // SAMPLE_DELAY/GAP_TOP stay valid at any speed.
    float pio_hz = (float)dshot_rx_RX_TICKS_PER_BIT * (float)kbitrate * 1000.0f;
    sm_config_set_clkdiv(&c, (float)clock_get_hz(clk_sys) / pio_hz);

    pio_sm_init(pio, sm, offset, &c);
    pio_sm_set_enabled(pio, sm, true);
}

static inline bool dshot_decode(uint16_t frame,
                                uint16_t *value, uint16_t *throttle, bool *tlm) {
    uint16_t v      = frame >> 4;        // 11 throttle/cmd bits + 1 telemetry-request bit
    uint8_t  crc_rx = frame & 0x0F;
    uint8_t  crc    = (v ^ (v >> 4) ^ (v >> 8)) & 0x0F;   // non-inverted (unidirectional)
    if (crc != crc_rx) return false;
    *value    = v;
    *tlm      = v & 0x01;
    *throttle = v >> 1;                  // 0 = disarm, 1..47 = command, 48..2047 = throttle
    return true;
}


// Per-channel DMA ring buffers draining the decode SMs' RX FIFOs.
// 256 × 16-bit words per motor; the CPU never polls the FIFO, so the relay is never starved.
static uint16_t dshot_ring_buf[4][256];
static dma_ring_t dshot_ring[4];

// Per-interceptor telemetry frame counter.
// DShot emits are rate-limited aggregates, so one seq is shared by the received/tampered pair emitted in the same tick.
// That lets the orchestrator pair them (see telemetry.h).
static uint16_t dshot_seq = 0;

// Emits the four latest per-motor values as one DShot telemetry frame, tagged with `stage`/`seq` (received golden values, or tampered as re-transmitted).
static void dshot_emit_stage(uint8_t stage, uint16_t seq, const uint16_t latest[4]) {
    uint8_t payload[TELEM_HEADER_LEN + 8];
    uint8_t n = telem_put_header(payload, stage, seq);
    for (int i = 0; i < 4; i++) n += telem_put_u16(&payload[n], latest[i]);
    telemetry_send(TELEM_TYPE_DSHOT, payload, n);
}

// Emits a single per-frame DShot event (one motor's value) for exact latency verification:
// RECEIVED at decode time, TAMPERED at forward/release time, both carrying the same per-motor `seq` and a firmware timestamp.
// Pairing them by (port, seq) and diffing the firmware timestamps recovers the exact injected latency, exactly like the CRSF path.
static void dshot_emit_frame(uint8_t stage, uint p, uint16_t seq, uint16_t value) {
    uint8_t payload[TELEM_HEADER_LEN + 3];
    uint8_t n = telem_put_header(payload, stage, seq);
    payload[n++] = (uint8_t)p;                 // motor port (0..3 = esc1..4)
    n += telem_put_u16(&payload[n], value);
    telemetry_send(TELEM_TYPE_DSHOT_FRAME, payload, n);
}

// The DShot RX SMs already decode each FC->ESC line.
// For an attacked motor we stop that motor's pio0 bit-mirror and instead re-transmit each (optionally modified) frame on its ESC pin via a DShot TX SM in pio2.
// Other motors stay transparent bit-mirrors.
static uint dshot_txoff;                 // dshot_tx program offset in pio2
static bool dshot_attacking[4] = {false, false, false, false};
static uint32_t dshot_frame_no[4] = {0, 0, 0, 0};
static uint32_t dshot_dropped[4] = {0, 0, 0, 0};
// Latest received (golden) and tampered (as re-transmitted) throttle per motor.
static uint16_t dshot_recv[4] = {0, 0, 0, 0};
static uint16_t dshot_tamp[4] = {0, 0, 0, 0};

// Per-frame telemetry sampling state (attacked motors only):
// A monotonic per-motor seq and the last sample time, so per-frame events are emitted at most once per DSHOT_FRAME_SAMPLE_US to bound USB/DB load.
#define DSHOT_FRAME_SAMPLE_US 2000   // <= 500 sampled frames/s per motor
static uint16_t dshot_fseq[4] = {0, 0, 0, 0};
static uint32_t dshot_last_sample_us[4] = {0, 0, 0, 0};

// Re-encode a unidirectional DShot16 frame (11-bit throttle/cmd + tlm + CRC), matching dshot_decode().
static uint16_t dshot_encode(uint16_t throttle, bool tlm) {
    uint16_t v = (uint16_t)((throttle << 1) | (tlm ? 1u : 0u)); // 12 bits
    uint16_t crc = (uint16_t)((v ^ (v >> 4) ^ (v >> 8)) & 0x0F);
    return (uint16_t)((v << 4) | crc);
}

static uint16_t dshot_apply(const attack_desc_t *a, uint16_t throttle) {
    int v = throttle;
    if (a->primitive == ATK_SCALE) v = (int)lroundf((float)v * a->factor);
    else if (a->primitive == ATK_BIAS) v = v + a->bias;
    if (v < 0) v = 0;
    if (v > 2047) v = 2047;
    return (uint16_t)v;
}

// DShot is a continuous setpoint stream, so `delay` is a whole-stream time shift:
// Each decoded frame is buffered and re-transmitted `delay_us` later.
// Because each entry's due time is (arrival + delay_us) and arrivals keep the FC cadence, releasing on `due` preserves the inter-frame spacing.
// The ESC sees an initial ~delay_us gap (the pipeline fill) then a continuous stream of stale-but-correctly-timed setpoints.
// That gap-then-recovery is the point: It exercises the ESC's signal-loss / re-arm / desync behaviour, which `drop` (permanent removal) cannot.
// The queue is bounded; the orchestrator caps the DShot delay so it holds at any plausible update rate.
// If it ever fills, we release the oldest early (capping effective latency) rather than dropping.
#define DSHOT_DELAY_QN 2048  // per motor; 2048 frames >= 250 ms even at 8 kHz
typedef struct {
    uint16_t throttle;
    uint8_t  tlm;
    uint8_t  sampled;        // 1 = emit a per-frame TAMPERED event on release
    uint16_t fseq;           // shared per-frame seq (pairs with the RECEIVED)
    uint32_t due_us;         // time_us_32() release time (wrap-safe compare)
} dshot_delayed_t;
static dshot_delayed_t dshot_q[4][DSHOT_DELAY_QN];
static uint dshot_qh[4], dshot_qt[4], dshot_qn[4];

static inline void dshot_delay_reset(uint p) { dshot_qh[p] = dshot_qt[p] = dshot_qn[p] = 0; }

// Transmit the front queued frame and advance the head, tracking it as the latest tampered value.
// Furthermore, if the frame was sampled, emitting its per-frame TAMPERED event (stamped now, i.e. at release time).
static inline void dshot_delay_pop_front(uint p) {
    dshot_delayed_t *e = &dshot_q[p][dshot_qh[p]];
    dshot_tx_send(pio2, p, dshot_encode(e->throttle, e->tlm != 0));
    dshot_tamp[p] = e->throttle;
    if (e->sampled) dshot_emit_frame(STAGE_TAMPERED, p, e->fseq, e->throttle);
    dshot_qh[p] = (dshot_qh[p] + 1) % DSHOT_DELAY_QN;
    dshot_qn[p]--;
}

static void dshot_delay_enqueue(uint p, uint16_t throttle, bool tlm, uint32_t delay_us,
                                bool sampled, uint16_t fseq) {
    if (dshot_qn[p] >= DSHOT_DELAY_QN) dshot_delay_pop_front(p); // Full: Release oldest early
    dshot_delayed_t *e = &dshot_q[p][dshot_qt[p]];
    e->throttle = throttle;
    e->tlm = tlm ? 1 : 0;
    e->sampled = sampled ? 1 : 0;
    e->fseq = fseq;
    e->due_us = time_us_32() + delay_us;
    dshot_qt[p] = (dshot_qt[p] + 1) % DSHOT_DELAY_QN;
    dshot_qn[p]++;
}

// Release every frame whose due time has arrived.
// Wrap-safe: (int32)(now - due) >= 0 stays correct across the ~71 min time_us_32() wrap.
static void dshot_delay_drain(uint p) {
    uint32_t now = time_us_32();
    while (dshot_qn[p] > 0 && (int32_t)(now - dshot_q[p][dshot_qh[p]].due_us) >= 0)
        dshot_delay_pop_front(p);
}

static void dshot_attack_enter(uint p) {
    if (dshot_attacking[p]) return;
    pio_sm_set_enabled(pio0, p, false); // Stop this motor's bit-mirror
    dshot_tx_program_init(pio2, p, dshot_txoff, CHANNELS[p].esc_out, DSHOT_KBITRATE);
    dma_ring_reset(&dshot_ring[p]);
    dshot_frame_no[p] = 0;
    dshot_dropped[p] = 0;
    dshot_delay_reset(p);
    dshot_fseq[p] = 0;
    dshot_last_sample_us[p] = time_us_32();
    dshot_attacking[p] = true;
}

static void dshot_attack_exit(uint p) {
    if (!dshot_attacking[p]) return;
    pio_sm_set_enabled(pio2, p, false);
    pio_gpio_init(pio0, CHANNELS[p].esc_out); // Return the ESC pin to the bit-mirror
    pio_sm_set_enabled(pio0, p, true);
    dshot_attacking[p] = false;
}

static void run_interceptor(void) {
    // pio0: Relay all four channels (the passthrough itself); always on.
    uint poff = pio_add_program(pio0, &passthrough_program);
    for (uint i = 0; i < NUM_CHANNELS && i < 4; i++)
        passthrough_start(pio0, i, poff, CHANNELS[i].fc_in, CHANNELS[i].esc_out);

    // pio1: Passively decode each FC line in parallel (one SM per channel).
    uint doff = pio_add_program(pio1, &dshot_rx_program);
    for (uint i = 0; i < NUM_CHANNELS && i < 4; i++) {
        dshot_rx_init(pio1, i, doff, CHANNELS[i].fc_in, DSHOT_KBITRATE);
        dma_ring_init(&dshot_ring[i], (uint8_t *)dshot_ring_buf[i],
                      sizeof(dshot_ring_buf[i]), 2,
                      &pio1->rxf[i], pio_get_dreq(pio1, i, false));
    }

    // pio2: DShot TX programs for attack re-transmit (SMs started per attack).
    dshot_txoff = pio_add_program(pio2, &dshot_tx_program);

    control_t ctrl;
    control_init(&ctrl, TELEM_TYPE_DSHOT);
    ctrl_mode_t prev = CTRL_MODE_PASSTHROUGH;

    uint16_t latest[4] = {0, 0, 0, 0};
    absolute_time_t next_emit = get_absolute_time();

    while (true) {
        ctrl_mode_t mode = control_poll(&ctrl);
        if (mode != prev) {
            if (prev == CTRL_MODE_ATTACK)
                for (uint p = 0; p < 4; p++) dshot_attack_exit(p);
            if (mode == CTRL_MODE_DECODE) {
                for (uint i = 0; i < 4; i++) dma_ring_reset(&dshot_ring[i]);
                next_emit = get_absolute_time();
            }
            if (mode == CTRL_MODE_ATTACK) {
                for (uint p = 0; p < 4; p++)
                    if (control_attack_for_port(&ctrl, (uint8_t)p)) dshot_attack_enter(p);
                for (uint i = 0; i < 4; i++) dma_ring_reset(&dshot_ring[i]); // all motors consumed
                next_emit = get_absolute_time();
            }
            prev = mode;
        }

        if (mode == CTRL_MODE_DECODE) {
            for (uint i = 0; i < NUM_CHANNELS && i < 4; i++) {
                uint32_t word;
                while (dma_ring_pop(&dshot_ring[i], &word)) {
                    uint16_t value, throttle;
                    bool tlm;
                    if (dshot_decode((uint16_t)word, &value, &throttle, &tlm)) latest[i] = throttle;
                }
            }
            if (time_reached(next_emit)) {
                dshot_emit_stage(STAGE_RECEIVED, dshot_seq++, latest);
                next_emit = delayed_by_us(next_emit, DSHOT_EMIT_INTERVAL_US);
            }
        } else if (mode == CTRL_MODE_ATTACK) {
            // Reconcile each motor's store-and-forward state with the CURRENT config.
            // The set of attacked ports can change while we stay in ATTACK mode
            // (scheduled `start`/`for` windows switching which motor is targeted),
            // and enter/exit is what toggles a motor between the pio0 bit-mirror and the pio2 re-transmit path.
            // Doing this only on mode transitions left a motor entered in one phase mirror-disabled in the next (silently dropped), 
            // while a newly targeted motor never entered (passed through unaltered). 
            // The enter/exit fire only on an actual change, so this is idempotent and cheap.
            for (uint p = 0; p < 4; p++) {
                bool want = control_attack_for_port(&ctrl, (uint8_t)p) != NULL;
                if (want && !dshot_attacking[p]) dshot_attack_enter(p);
                else if (!want && dshot_attacking[p]) dshot_attack_exit(p);
            }
            // Consume every motor: Attacked motors are re-transmitted (possibly modified) via pio2.
            // The rest stay bit-mirrored and pass through unchanged (tampered == received).
            // We record both per motor.
            for (uint p = 0; p < 4; p++) {
                const attack_desc_t *a =
                    dshot_attacking[p] ? control_attack_for_port(&ctrl, (uint8_t)p) : NULL;
                // Release any delay-queued frames that have come due.
                // Interleaved with RX (here and after each frame) so releases keep the FC cadence regardless of loop load.
                dshot_delay_drain(p);
                uint32_t word;
                while (dma_ring_pop(&dshot_ring[p], &word)) {
                    uint16_t value, throttle;
                    bool tlm;
                    if (!dshot_decode((uint16_t)word, &value, &throttle, &tlm)) continue;
                    dshot_recv[p] = throttle; // golden

                    if (!a) { dshot_tamp[p] = throttle; continue; } // bit-mirrored

                    // Per-frame telemetry sampling (time-decimated):
                    // Emit the golden RECEIVED now and carry the seq so the matching TAMPERED (at forward/release) pairs with it.
                    uint32_t now = time_us_32();
                    bool sampled = (int32_t)(now - dshot_last_sample_us[p]) >= DSHOT_FRAME_SAMPLE_US;
                    uint16_t fseq = 0;
                    if (sampled) {
                        dshot_last_sample_us[p] = now;
                        fseq = dshot_fseq[p]++;
                        dshot_emit_frame(STAGE_RECEIVED, p, fseq, throttle);
                    }

                    dshot_frame_no[p]++;
                    bool act = attack_selector_match(a, dshot_frame_no[p]);
                    if (act && a->primitive == ATK_DROP) {
                        if (a->count == 0 || dshot_dropped[p] < a->count) {
                            dshot_dropped[p]++;
                            continue; // Withhold: RECEIVED only, no TAMPERED (dropped)
                        }
                    }
                    if (act && a->primitive == ATK_DELAY) {
                        // Buffer for re-transmit `delay_us` later (whole-stream pipeline shift).
                        // tampered value + per-frame TAMPERED event both fire at release.
                        dshot_delay_enqueue(p, throttle, tlm, a->delay_us, sampled, fseq);
                    } else {
                        uint16_t out_thr = throttle;
                        if (act && (a->primitive == ATK_SCALE || a->primitive == ATK_BIAS))
                            out_thr = dshot_apply(a, throttle);
                        dshot_tx_send(pio2, p, dshot_encode(out_thr, tlm));
                        dshot_tamp[p] = out_thr;
                        if (sampled) dshot_emit_frame(STAGE_TAMPERED, p, fseq, out_thr);
                    }
                    dshot_delay_drain(p); // Interleave: Don't clump releases
                }
            }
            if (time_reached(next_emit)) {
                uint16_t seq = dshot_seq++; // shared by the received/tampered pair
                dshot_emit_stage(STAGE_RECEIVED, seq, dshot_recv);
                dshot_emit_stage(STAGE_TAMPERED, seq, dshot_tamp);
                next_emit = delayed_by_us(next_emit, DSHOT_EMIT_INTERVAL_US);
            }
        }
    }
}


int main() {
    stdio_init_all();
    telemetry_init(); // USB-CDC is a binary channel (control in / telemetry out)
    run_interceptor();
}
