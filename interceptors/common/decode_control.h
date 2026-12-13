// Over USB-CDC: Orchestrator to interceptor is the control link; Interceptor to orchestrator is the telemetry link.
// Selects the interceptor's mode at runtime: transparent passthrough (power-on default), decode-passthrough, or attack.
//
// Control frame (host -> interceptor):
//   [0] CTRL_SYNC = 0xAC
//   [1] CMD       (CTRL_CMD_*)
//   [2] LEN       (payload length, bytes; 0 for simple commands)
//   [3 .. 3+LEN)  payload
//   [3+LEN]       CRC8-DVB-S2 over CMD + LEN + payload
//
// The orchestrator resends the active command periodically as a keepalive.
// if nothing valid arrives for `CTRL_KEEPALIVE_TIMEOUT_MS` the interceptor reverts to passthrough.
// `IDENTIFY` is a query: The interceptor answers with a `TELEM_TYPE_IDENTITY` telemetry frame.

#pragma once

#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#include "pico/stdlib.h"
#include "telemetry.h"

#define CTRL_SYNC 0xAC

#define CTRL_CMD_PASSTHROUGH  0x00
#define CTRL_CMD_DECODE       0x01
#define CTRL_CMD_IDENTIFY     0x02
#define CTRL_CMD_ATTACK       0x03 // payload: [n_attacks][attack_desc_t]*n
#define CTRL_CMD_ATTACK_CLEAR 0x04

#define CTRL_KEEPALIVE_TIMEOUT_MS 2000

// Attack primitives (must match the Rust side).
#define ATK_DROP   0
#define ATK_SCALE  1
#define ATK_BIAS   2
#define ATK_DELAY  3
#define ATK_REPLAY 4

// Frame selector kinds.
#define SEL_ALL_FRAMES 0
#define SEL_EVERY_N    1

// Whole-frame / default field marker.
#define ATK_FIELD_DEFAULT 0xFF

// One configured attack.
// Byte layout is fixed and shared with the Rust serialiser (24 bytes, little-endian).
// NOTE: Do not reorder.
typedef struct __attribute__((packed)) {
    uint8_t  port;          // interceptor-specific line/channel selector
    uint8_t  primitive;     // ATK_*
    uint8_t  field;         // channel/field index; ATK_FIELD_DEFAULT = whole frame
    uint8_t  selector_kind; // SEL_*
    uint32_t selector_n;    // for SEL_EVERY_N
    uint32_t count;         // drop: frames to drop (0 = unlimited)
    float    factor;        // scale
    int32_t  bias;          // bias offset, field's native units
    uint32_t delay_us;      // delay
} attack_desc_t;

#define CTRL_MAX_ATTACKS 4

typedef enum {
    CTRL_MODE_PASSTHROUGH = 0,
    CTRL_MODE_DECODE = 1,
    CTRL_MODE_ATTACK = 2,
} ctrl_mode_t;

typedef struct {
    ctrl_mode_t   mode;
    attack_desc_t attacks[CTRL_MAX_ATTACKS];
    uint8_t       n_attacks;
    uint8_t       identity_kind; // TELEM_TYPE_* of this interceptor

    // Byte-stream parser state.
    uint8_t         pos; // 0 sync, 1 cmd, 2 len, 3 payload, 4 crc
    uint8_t         cmd;
    uint8_t         len;
    uint8_t         pidx;
    uint8_t         payload[128];
    absolute_time_t last_cmd;
} control_t;

static inline void control_init(control_t *c, uint8_t identity_kind) {
    memset(c, 0, sizeof(*c));
    c->mode = CTRL_MODE_PASSTHROUGH;
    c->identity_kind = identity_kind;
    c->last_cmd = get_absolute_time();
}

static inline void control_handle_command(control_t *c) {
    switch (c->cmd) {
        case CTRL_CMD_PASSTHROUGH:
            c->mode = CTRL_MODE_PASSTHROUGH;
            c->n_attacks = 0;
            break;
        case CTRL_CMD_DECODE:
            c->mode = CTRL_MODE_DECODE;
            c->last_cmd = get_absolute_time();
            break;
        case CTRL_CMD_IDENTIFY:
            telemetry_send(TELEM_TYPE_IDENTITY, &c->identity_kind, 1);
            break;
        case CTRL_CMD_ATTACK: {
            uint8_t n = c->len ? c->payload[0] : 0;
            if (n > CTRL_MAX_ATTACKS) n = CTRL_MAX_ATTACKS;
            if (1 + (uint32_t)n * sizeof(attack_desc_t) <= c->len) {
                memcpy(c->attacks, &c->payload[1], (size_t)n * sizeof(attack_desc_t));
                c->n_attacks = n;
                c->mode = CTRL_MODE_ATTACK;
                c->last_cmd = get_absolute_time();
            }
            break;
        }
        case CTRL_CMD_ATTACK_CLEAR:
            c->mode = CTRL_MODE_PASSTHROUGH;
            c->n_attacks = 0;
            break;
        default:
            break;
    }
}

// Non-blocking: Consume any pending control bytes from USB-CDC and update state.
// Returns the (possibly unchanged) current mode.
static inline ctrl_mode_t control_poll(control_t *c) {
    int ch;
    while ((ch = getchar_timeout_us(0)) != PICO_ERROR_TIMEOUT) {
        uint8_t b = (uint8_t)ch;
        switch (c->pos) {
            case 0:
                if (b == CTRL_SYNC) c->pos = 1;
                break;
            case 1:
                c->cmd = b;
                c->pos = 2;
                break;
            case 2:
                c->len = b;
                c->pidx = 0;
                c->pos = (b == 0) ? 4 : 3;
                break;
            case 3:
                if (c->pidx < sizeof(c->payload)) c->payload[c->pidx] = b;
                if (++c->pidx >= c->len) c->pos = 4;
                break;
            default: { // CRC
                uint8_t tmp[2 + sizeof(c->payload)];
                tmp[0] = c->cmd;
                tmp[1] = c->len;
                memcpy(&tmp[2], c->payload, c->len);
                if (b == telem_crc8(tmp, (uint32_t)c->len + 2)) control_handle_command(c);
                c->pos = 0;
                break;
            }
        }
    }

    // Keepalive timeout: The interceptor falls back to passthrough if the orchestrator went offline.
    if (c->mode != CTRL_MODE_PASSTHROUGH &&
        absolute_time_diff_us(c->last_cmd, get_absolute_time()) >
            (int64_t)CTRL_KEEPALIVE_TIMEOUT_MS * 1000) {
        c->mode = CTRL_MODE_PASSTHROUGH;
        c->n_attacks = 0;
    }
    return c->mode;
}

// Returns the first configured attack targeting `port`, or NULL.
static inline const attack_desc_t *control_attack_for_port(const control_t *c, uint8_t port) {
    if (c->mode != CTRL_MODE_ATTACK) return NULL;
    for (uint8_t i = 0; i < c->n_attacks; i++)
        if (c->attacks[i].port == port) return &c->attacks[i];
    return NULL;
}

// Does the selector act on frame number `frame_no` (1-based)?
static inline bool attack_selector_match(const attack_desc_t *a, uint32_t frame_no) {
    if (a->selector_kind == SEL_EVERY_N) return a->selector_n && (frame_no % a->selector_n == 0);
    return true; // SEL_ALL_FRAMES
}
