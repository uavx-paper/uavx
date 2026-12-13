// Lock-free DMA capture from a PIO RX FIFO into a RAM ring buffer.
//
// A "data" DMA channel drains the PIO SM's RX FIFO (paced by the SM's RX DREQ) into a linear buffer.
// A chained "control" channel reloads the data channel's write pointer back to the buffer base when it completes.
// The decode loop just reads whatever the producer has written so far.
// This keeps the CPU off the FIFO hot path and never back-pressures (a full ring simply overwrites the oldest, unread data).
//
// The consumer computes the producer position from the data channel's live write address, so no interrupts are needed.

#pragma once

#include <stdint.h>

#include "hardware/dma.h"
#include "hardware/pio.h"

typedef struct {
    int      data_chan;
    int      ctrl_chan;
    uint8_t *buf;        // ring base
    uint32_t buf_bytes;  // total buffer size in bytes
    uint32_t elt_bytes;  // element size: 1, 2 or 4
    uint32_t count;      // number of elements (buf_bytes / elt_bytes)
    uint32_t read_pos;   // consumer index, in elements
    uint8_t *ctrl_src;   // holds buf base, source for the control channel
    uint32_t ctrl_base;  // value stored at ctrl_src (kept alive for its lifetime)
} dma_ring_t;

static inline enum dma_channel_transfer_size dma_ring_xfer_size(uint32_t elt_bytes) {
    return elt_bytes == 1 ? DMA_SIZE_8 : (elt_bytes == 2 ? DMA_SIZE_16 : DMA_SIZE_32);
}

// `src` is the FIFO read address (e.g. &pio->rxf[sm], possibly byte-offset for mini-UART where the byte sits in the MSB).
// `dreq` is pio_get_dreq(pio, sm, false).
static inline void dma_ring_init(dma_ring_t *r, uint8_t *buf, uint32_t buf_bytes,
                                 uint32_t elt_bytes, const volatile void *src, uint dreq) {
    r->buf = buf;
    r->buf_bytes = buf_bytes;
    r->elt_bytes = elt_bytes;
    r->count = buf_bytes / elt_bytes;
    r->read_pos = 0;
    r->ctrl_base = (uint32_t)(uintptr_t)buf;
    r->ctrl_src = (uint8_t *)&r->ctrl_base;

    r->data_chan = dma_claim_unused_channel(true);
    r->ctrl_chan = dma_claim_unused_channel(true);

    // Data channel: FIFO -> buffer, paced by the PIO RX DREQ, chained to ctrl.
    dma_channel_config dc = dma_channel_get_default_config(r->data_chan);
    channel_config_set_transfer_data_size(&dc, dma_ring_xfer_size(elt_bytes));
    channel_config_set_read_increment(&dc, false);
    channel_config_set_write_increment(&dc, true);
    channel_config_set_dreq(&dc, dreq);
    channel_config_set_chain_to(&dc, r->ctrl_chan);
    dma_channel_configure(r->data_chan, &dc, buf, src, r->count, false);

    // Control channel: On data completion, rewrite data's write pointer back to the base (via the trigger alias) to restart capture.
    // One 32-bit transfer.
    dma_channel_config cc = dma_channel_get_default_config(r->ctrl_chan);
    channel_config_set_transfer_data_size(&cc, DMA_SIZE_32);
    channel_config_set_read_increment(&cc, false);
    channel_config_set_write_increment(&cc, false);
    dma_channel_configure(
        r->ctrl_chan, &cc,
        &dma_hw->ch[r->data_chan].al2_write_addr_trig, // write-addr trigger alias
        r->ctrl_src, 1, false);

    dma_channel_start(r->data_chan);
}

// Current producer index (in elements) derived from the live write address.
static inline uint32_t dma_ring_producer(const dma_ring_t *r) {
    uint32_t w = dma_hw->ch[r->data_chan].write_addr;
    uint32_t off = w - (uint32_t)(uintptr_t)r->buf;
    // During the brief control-channel restart, write_addr may momentarily read the base; clamping to the buffer keeps the index valid.
    if (off >= r->buf_bytes) off = 0;
    return off / r->elt_bytes;
}

// Discards any captured-but-unread data by fast-forwarding the read cursor to the current producer position.
// Use when (re)entering decode mode so a backlog captured while idle is skipped instead of emitted as a stale burst.
static inline void dma_ring_reset(dma_ring_t *r) {
    r->read_pos = dma_ring_producer(r);
}

// Pops the next element if one is available.
// Returns true and fills *out (as a zero-extended u32) when data was read.
static inline bool dma_ring_pop(dma_ring_t *r, uint32_t *out) {
    uint32_t prod = dma_ring_producer(r);
    if (r->read_pos == prod) return false;

    uint32_t idx = r->read_pos;
    switch (r->elt_bytes) {
        case 1: *out = ((volatile uint8_t  *)r->buf)[idx]; break;
        case 2: *out = ((volatile uint16_t *)r->buf)[idx]; break;
        default:*out = ((volatile uint32_t *)r->buf)[idx]; break;
    }
    r->read_pos = (idx + 1) % r->count;
    return true;
}
