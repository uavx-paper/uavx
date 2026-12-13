# Ground-Truth Sensors (RPM, Power, LEDs)

Firmware for the Raspberry Pi Pico 2 (RP2350) that reads UAVx's **external ground-truth sensors**.
These measure what *physically* happens on the ToE, independently of the flight controller, so the FC cannot falsify them:

- **Motor RPM** from four quadrature rotary encoders (CUI AMT102-V), one per motor shaft, decoded in PIO.
- **FC power draw** (bus voltage, current, power) from an INA260 sensor over I²C.
- **Activity LEDs** in the ToE case: a WS2812 strip turns green while any motor turns (|RPM| > 1) and red otherwise.

Measurements are streamed to the ToE compute node over USB-CDC as binary packets, where [`rpm-power-telemetry`](../rpm-power-telemetry) parses them and writes them to InfluxDB.

## Pinout

| Function | GPIO |
|---|---|
| Encoder 1 (A, B) | GP8, GP9 |
| Encoder 2 (A, B) | GP6, GP7 |
| Encoder 3 (A, B) | GP2, GP3 |
| Encoder 4 (A, B) | GP4, GP5 |
| INA260 SDA / SCL (`i2c1`, 400 kHz, address `0x40`) | GP18 / GP19 |
| WS2812 data in (90 pixels) | GP0 |

Encoders are configured for 2048 PPR (DIP switches `0,0,0,0`; max. 7500 RPM), i.e., 8192 counts per revolution with quadrature decoding.
RPM is computed once per second (`sampling_interval_ms`).

## Output format

All packets are written with `putchar_raw()` (no CRLF translation).
Receivers must frame on **magic byte + fixed length** and verify the XOR checksum; the trailing `0x0A` is a sanity byte, not a delimiter, because payload bytes may equal `0x0A`.

| Packet | Length | Layout |
|---|---|---|
| RPM | 19 B | `0xAA` · 4 × float32 LE (RPM, motors 1–4) · XOR checksum over the payload · `0x0A` |
| Power | 15 B | `0xAB` · 3 × float32 LE (voltage [V], current [A], power [W]) · XOR checksum over the payload · `0x0A` |

With `-DUSE_DEBUG=ON`, the firmware additionally prints human-readable lines (`rpm_0: …`, `ina260: … V, … A, … W`).

## Building and flashing

Install [`picotool`](https://github.com/raspberrypi/picotool) (build it or use a [pre-built release](https://github.com/raspberrypi/pico-sdk-tools/releases)).
For example, on Linux:

```sh
wget https://github.com/raspberrypi/pico-sdk-tools/releases/download/v2.2.0-3/picotool-2.2.0-a4-x86_64-lin.tar.gz
tar -xvzf picotool-2.2.0-a4-x86_64-lin.tar.gz
./picotool/picotool help
```

The Pico SDK is expected at `./pico-sdk` (git-ignored). Configure and build for the Pico 2:

```sh
git clone --branch 2.2.0 --recurse-submodules https://github.com/raspberrypi/pico-sdk.git
cmake -S . -B build -DPICO_BOARD=pico2          # add -DUSE_DEBUG=ON for debug prints
cmake --build build --target rpm_power_draw_led
```

Flash the binary (you may need `sudo` to access the device):

```sh
picotool load build/rpm_power_draw_led.uf2 -f
```

To inspect the stream:

```sh
screen /dev/ttyACM0 115200
```

> UART stdio is disabled (`pico_enable_stdio_uart(... 0)`) because GP0, the default UART TX pin, drives the LED strip.
> All output goes over USB.

## Licensing

The firmware is MIT-licensed (see [`../LICENSE`](../LICENSE)), except for two PIO programs taken from [pico-examples](https://github.com/raspberrypi/pico-examples): `rpm_power_draw_led/quadrature_encoder.pio` (Copyright (c) 2023 Raspberry Pi (Trading) Ltd.) and `rpm_power_draw_led/ws2812.pio` (Copyright (c) 2020 Raspberry Pi (Trading) Ltd.). Both remain under BSD-3-Clause, as stated in their headers.
