# Interceptors

Firmware for the UAVx **interceptors**:
Raspberry Pi Pico 2 (RP2350) boards inserted in-line on a link between the flight controller (FC) and one of its peripherals.
Each interceptor relays the link transparently and, on command from the host orchestrator ([`../uavx`](../uavx)), decodes or manipulates the traffic.

| Folder | Link | Protocol | Wire speed |
|---|---|---|---|
| [`crsf/`](crsf) | ELRS RX → FC (RC channels) | CRSF | 420 kBd UART |
| [`dshot/`](dshot) | FC → ESC (4 motors) | DShot600 | 600 kbit/s |
| [`ubx/`](ubx) | GPS → FC | u-blox UBX (NAV-PVT) | 38.4 kBd UART |
| [`irc_tramp/`](irc_tramp) | FC → VTX (control) | IRC Tramp (half-duplex, single wire) | 9.6 kBd UART |
| [`common/`](common) | shared code | — | — |

## Modes

Every interceptor boots in **passthrough** and is switched at runtime by the orchestrator:

| Mode | Behaviour |
|---|---|
| **passthrough** | PIO bit-mirror (`mov pins, pins`): each input edge is copied to the output pin (content-agnostic). |
| **decode** | passthrough **plus** a passive PIO receiver that decodes frames and reports them as `received` telemetry. |
| **attack** | store-and-forward on the attacked direction: receive a full frame, apply the primitive (`drop`/`scale`/`bias`/`delay`/`replay`), recompute the checksum/CRC, re-transmit, and report `received` + `tampered`. |

IRC Tramp is the exception: because the line is half-duplex, it is always relayed **byte-by-byte** (cut-through), never bit-mirrored.

## Host link (USB-CDC)

Each board enumerates as a USB-CDC serial device. The same channel carries both directions:

- **Control (host → interceptor)** — [`common/decode_control.h`](common/decode_control.h): frames start with `0xAC`, end with a CRC8 (DVB-S2). Commands select the mode, carry attack descriptors, and answer an `IDENTIFY` query so the orchestrator knows which link a board sits on. The orchestrator resends the active command as a **keepalive**; if nothing valid arrives for **2 s**, the interceptor reverts to passthrough (a crashed host can never leave an attack running).
- **Telemetry (interceptor → host)** — [`common/telemetry.h`](common/telemetry.h): frames start with `0x7E` (`TYPE`, `LEN`, payload, CRC8). This format must stay byte-compatible with the Rust decoder in [`../uavx/crates/persistence/src/frame.rs`](../uavx/crates/persistence/src/frame.rs).

Shared PIO programs (`uart_rx.pio`, `uart_tx.pio`) and a DMA ring buffer (`dma_ring.h`) also live in `common/`.

## Pinout

GPIO numbers are RP2350 chip pins (`GPn`).

| Interceptor | Input (tap) | Output (drive) | Notes |
|---|---|---|---|
| CRSF | GP5 ← RX TX (RC channels) | GP0 → FC RX | attacked direction |
| | GP1 ← FC TX (telemetry) | GP4 → RX RX | bit-mirror only; also passively decoded for flight-mode capture |
| DShot | M1 GP13, M2 GP12, M3 GP10, M4 GP11 (from FC) | M1 GP17, M2 GP18, M3 GP20, M4 GP19 (to ESC) | per-motor channels |
| UBX | GP13 ← GPS TX | GP4 → FC RX | attacked direction (NAV-PVT) |
| | GP5 ← FC TX | GP12 → GPS RX | bit-mirror only |
| IRC Tramp | GP2 ↔ FC Tramp pad | GP3 ↔ VTX control pad | half-duplex relay |

## Building and flashing

Each interceptor is a standalone Pico SDK project. The SDK is expected at `<interceptor>/pico-sdk` (git-ignored):

```sh
cd crsf                                   # or dshot, ubx, irc_tramp
git clone --branch 2.2.0 --recurse-submodules https://github.com/raspberrypi/pico-sdk.git
cmake -S . -B build -DPICO_BOARD=pico2    # add -DUSE_DEBUG=ON for debug output
cmake --build build --target crsf         # target = folder name
```

Flash the resulting `.uf2` with [`picotool`](https://github.com/raspberrypi/picotool):

```sh
picotool load build/crsf.uf2 -f
```

Requires the Arm GNU toolchain (`arm-none-eabi-gcc`), CMake ≥ 3.13, and Pico SDK 2.2.0 (the version CI builds with).

> **Note.** UART stdio is disabled on all interceptors (`pico_enable_stdio_uart(... 0)`) because the default UART pins are used as data lines; all host communication goes over USB.

## Licensing

The interceptor firmware is MIT-licensed (see [`../LICENSE`](../LICENSE)), except for the PIO programs derived from [pico-examples](https://github.com/raspberrypi/pico-examples): `common/uart_rx.pio`, `common/uart_tx.pio`, and `irc_tramp/irc_tramp/tramp_uart.pio`. These remain under BSD-3-Clause, Copyright (c) 2020 Raspberry Pi (Trading) Ltd., as stated in their headers.
