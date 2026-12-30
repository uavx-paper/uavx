# Overhead Measurement

Oscilloscope measurements of the **propagation delay** each UAVx interceptor adds to its link, in each of its three modes (passthrough, decode–passthrough, attack).
The results are the "Measured Overhead" rows of Table III in the paper.

## Method

Each interceptor sits **in-line** between two devices of the ToE and relays the signal between them.
Its overhead is the time between an edge arriving at its input and the corresponding edge leaving its output.

**Threshold crossing.** Every device on the measured links (FC, ESC, GPS, VTX, and the interceptors) has a 3.3 V CMOS input that registers a transition only when the line crosses V<sub>IH</sub> ≈ 2 V (HIGH) or V<sub>IL</sub> ≈ 1 V (LOW).
The delay is therefore measured from the input line crossing that threshold to the output line crossing it, i.e., between the instants the interceptor and the downstream device register the edge.
We do not use the edge onset or the 50 % point, because the drivers switch slowly:
Betaflight configures the STM32F4 UART pins at the lowest slew rate ([`GPIO_Low_Speed`](https://github.com/betaflight/betaflight/blob/5f2df39f/src/platform/common/stm32/serial_uart_hw.c#L139-L162); [STM32F405 datasheet](https://www.st.com/resource/en/datasheet/stm32f405zg.pdf), Table 50: rise/fall times up to ~100 ns).

**Instrumentation.** A **Keysight InfiniiVision DSOX6004A** oscilloscope probes the interceptor's input and output pins simultaneously.
Captures were exported from the oscilloscope as CSV (waveforms), BMP or PNG (screenshots), and TXT (instrument settings).

**Modes.**
- **Passthrough** and **decode–passthrough** (CRSF, DShot, UBX): The PIO mirrors each bit from input to output, so the delay is a few nanoseconds and independent of frame content. Decoding happens off the wire path and adds no delay.
- **IRC Tramp** is a half-duplex single-wire link, so the interceptor relays byte by byte (cut-through) in both modes, adding about one byte time (~1 ms at 9600 Bd). It is measured in both directions: **A** = FC → VTX (command), **B** = VTX → FC (reply).
- **Attack** is store-and-forward: The interceptor receives a whole frame, applies the primitive, recomputes the checksum, and re-transmits it, so the delay is about one frame time plus processing.

## Measurements

| # | Folder (`data/`) | Interceptor | Mode | Scenario | Measured delay | Table III |
|---|---|---|---|---|---|---|
| 0 | `0-ubx-passthrough` | UBX | passthrough | — | 13.8 ns | UBX, Passthrough |
| 1 | `1-irc-tramp-passthrough` | IRC Tramp | passthrough | — | A 1.031 ms, B 1.044 ms | IRC Tramp, Passthrough (1.04 ms, mean of A and B) |
| 2 | `2-irc-tramp-decode-passthrough` | IRC Tramp | decode–passthrough | — | A 1.026 ms, B 1.018 ms | IRC Tramp, Decode–Passthrough (1.02 ms, mean of A and B) |
| 3 | `3-crsf-passthrough` | CRSF | passthrough | — | 14.1 ns | CRSF, Passthrough |
| 4 | `4-crsf-passthrough-payload` | CRSF | passthrough | — | (payload check, see below) | — |
| 5 | `5-crsf-decode-passthrough` | CRSF | decode–passthrough | — | 14.7 ns | CRSF, Decode–Passthrough |
| 6 | `6-crsf-scale-throttle-50` | CRSF | attack | [`crsf_scale_throttle_50`](../../attack-scenarios/crsf/crsf_scale_throttle_50.uavx) | 675.9 µs | CRSF, Attack |
| 7 | `7-irc-tramp-attack-power-scale-50` | IRC Tramp | attack | [`irc_tramp_scale_power`](../../attack-scenarios/irc_tramp/irc_tramp_scale_power.uavx) | A 17.20 ms, B 18.69 ms | IRC Tramp, Attack (17.95 ms, mean of A and B) |
| 8 | `8-dshot-passthrough` | DShot | passthrough | — | 11.0 ns | DShot600, Passthrough |
| 9 | `9-dshot-decode-passthrough` | DShot | decode–passthrough | — | 9.9 ns | DShot600, Decode–Passthrough |
| 10 | `10-dshot-attack-motor1-scale-50` | DShot | attack | [`dshot_scale_50`](../../attack-scenarios/dshot/dshot_scale_50.uavx) | 30.08 µs | DShot600, Attack |
| 11 | `11-ubx-passthrough-payload` | UBX | passthrough | — | (payload check) | — |
| 12 | `12-ubx-decode-passthrough` | UBX | decode–passthrough | — | 9.9 ns | UBX, Decode–Passthrough |
| 13 | `13-ubx-attack-lat-bias` | UBX | attack | [`ubx_lat_bias`](../../attack-scenarios/ubx/ubx_lat_bias.uavx) | 26.12 ms | UBX, Attack |

The UBX attack (`lat_bias`) biases the **latitude**; it does not inject a delay. Its 26 ms is the store-and-forward time of one ~100-byte NAV-PVT frame at 38.4 kBd.

### Plots

<table>
  <tr><th></th><th>DShot600</th><th>CRSF</th><th>UBX</th><th>IRC Tramp</th></tr>
  <tr>
    <th>Passthrough</th>
    <td><a href="plots/8_dshot_overhead_passthrough.png"><img src="plots/previews/8_dshot_overhead_passthrough.png" alt="8_dshot_overhead_passthrough" width="200"></a></td>
    <td><a href="plots/3_crsf_overhead_passthrough.png"><img src="plots/previews/3_crsf_overhead_passthrough.png" alt="3_crsf_overhead_passthrough" width="200"></a></td>
    <td><a href="plots/0_ubx_overhead_passthrough.png"><img src="plots/previews/0_ubx_overhead_passthrough.png" alt="0_ubx_overhead_passthrough" width="200"></a></td>
    <td><a href="plots/1_irc_tramp_overhead_passthrough.png"><img src="plots/previews/1_irc_tramp_overhead_passthrough.png" alt="1_irc_tramp_overhead_passthrough" width="200"></a></td>
  </tr>
  <tr>
    <th>Decode–passthrough</th>
    <td><a href="plots/9_dshot_overhead_decode.png"><img src="plots/previews/9_dshot_overhead_decode.png" alt="9_dshot_overhead_decode" width="200"></a></td>
    <td><a href="plots/5_crsf_overhead_decode.png"><img src="plots/previews/5_crsf_overhead_decode.png" alt="5_crsf_overhead_decode" width="200"></a></td>
    <td><a href="plots/12_ubx_overhead_decode.png"><img src="plots/previews/12_ubx_overhead_decode.png" alt="12_ubx_overhead_decode" width="200"></a></td>
    <td><a href="plots/2_irc_tramp_overhead_decode.png"><img src="plots/previews/2_irc_tramp_overhead_decode.png" alt="2_irc_tramp_overhead_decode" width="200"></a></td>
  </tr>
  <tr>
    <th>Attack</th>
    <td><a href="plots/10_dshot_overhead_attack.png"><img src="plots/previews/10_dshot_overhead_attack.png" alt="10_dshot_overhead_attack" width="200"></a></td>
    <td><a href="plots/6_crsf_overhead_attack.png"><img src="plots/previews/6_crsf_overhead_attack.png" alt="6_crsf_overhead_attack" width="200"></a></td>
    <td><a href="plots/13_ubx_overhead_attack.png"><img src="plots/previews/13_ubx_overhead_attack.png" alt="13_ubx_overhead_attack" width="200"></a></td>
    <td><a href="plots/7_irc_tramp_overhead_attack.png"><img src="plots/previews/7_irc_tramp_overhead_attack.png" alt="7_irc_tramp_overhead_attack" width="200"></a></td>
  </tr>
</table>

### Probed Pins

| Interceptor | Input (source) | Output (downstream) |
|---|---|---|
| UBX | GPIO 13, GPS TX → Pico | GPIO 4, Pico → FC RX |
| CRSF | GPIO 5, ELRS RX TX → Pico | GPIO 0, Pico → FC RX (UART2) |
| DShot (motor 1) | GPIO 13, FC → Pico | GPIO 17, Pico → ESC 1 |
| IRC Tramp | GPIO 2, FC side | GPIO 3, VTX side (half-duplex: input and output swap with the direction) |

### Payload Checks

Measurements 4 and 11 (and the decoded frames in 6) verify the **content** of the relayed frames with the oscilloscope's serial decoder.
In passthrough, the output frame is byte-for-byte identical to the input frame.
In the CRSF attack (measurement 6, `CRSF_SCALE_THRO_2_SBUS1_RX.csv` / `_TX.csv`), only the throttle bits and the CRC change:

```
RX:  C8 18 16 | E0 FB 1E F8 C0 F7 8B 5F FC E2 17 BF F8 C5 2F 7E 01 00 00 4C 7C E2 | 75
TX:  C8 18 16 | E0 FB 1E 7C C0 F7 8B 5F FC E2 17 BF F8 C5 2F 7E 01 00 00 4C 7C E2 | 01
                         ^^                                                         ^^
                      F8 -> 7C                                                CRC 75 -> 01
```

CRSF packs 16 channels of 11 bits LSB-first into the payload.
Channel 2 (throttle) occupies bits 22–32, i.e., payload bytes 2–4:

$$\text{ch}_2 = ((\text{B}_4 \mathbin{\&} \text{0x01}) \ll 10) \mid (\text{B}_3 \ll 2) \mid (\text{B}_2 \gg 6)$$

| Frame | B<sub>2</sub> (`0x1E`), bits 6–7 | B<sub>3</sub> | B<sub>4</sub> (`0xC0`), bit 0 | 11-bit value | Decimal |
|---|---|---|---|---|---|
| RX (input) | `00` | `0xF8` = `11111000` | `0` | `01111100000` | **992** |
| TX (output) | `00` | `0x7C` = `01111100` | `0` | `00111110000` | **496** |

The throttle is halved (992 → 496), as the scenario specifies (`scale 0.5`).

## Dataset Structure

```
overhead-measurement/
├── data/<#>-<interceptor>-<mode>/   one folder per measurement (table above)
└── plots/                           one R script per measurement, plus its results
```

Each `data/` folder contains one oscilloscope session.
Files are named `<PREFIX>_<capture>[_<channel>].<ext>`:

| File | Contents |
|---|---|
| `<PREFIX>_<n>.txt` | instrument settings of capture *n* (channel scale and probe ratio, trigger, timebase, acquisition) |
| `<PREFIX>_0.bmp` | screenshot of the oscilloscope display (`UBX_0.png` in measurement 0) |
| `<PREFIX>_1.csv` | **the waveform used for the measurement**: time (s) and both channels (V), probe-corrected |
| `<PREFIX>_2_<channel>.csv` | the same signals exported per channel: `RX1`/`TX1` or `1`/`2` (analog, V), and `SBUS1_RX`/`SBUS1_TX` (serial-decoder output: one row per decoded start bit, byte, and stop bit) |
| `UBX_ATTACK_3.csv` | serial-decoder listing (decoded bytes with timestamps) of the UBX attack |

Exception: in measurement 0, the measured waveform is `UBX_2.csv` (`UBX_1_1.csv`/`UBX_1_2.csv` are the per-channel exports), and the screenshot is a PNG.
Measurement 4 numbers its captures 4–6 instead of 0–2.

Each measurement in `plots/` has three kinds of files:

| File | Contents |
|---|---|
| `<#>_<interceptor>_overhead_<mode>.R` | reads the measured waveform, finds the threshold crossings on input and output, and plots them |
| `<#>_<interceptor>_overhead_<mode>_measurement.csv` | the result: threshold levels, crossing times, and the delay |
| `<#>_<interceptor>_overhead_<mode>.pdf` / `.png` | the figure |
| `previews/<#>_<interceptor>_overhead_<mode>.png` | 800 px preview of the figure, shown in [Figures](#figures) |

## Reproducing the Results

Requires R with `ggplot2`, `scales`, and `patchwork`:

```sh
cd plots
Rscript 3_crsf_overhead_passthrough.R    # writes 3_crsf_overhead_passthrough{.pdf,.png,_measurement.csv}
```

Each script must be run from `plots/`; it reads its waveform from `../data/`.

To regenerate the previews after changing a plot (requires ImageMagick and `pngquant`):

```sh
cd plots
for f in [0-9]*.png; do
  magick "$f" -resize 800x -strip previews/"$f"
  pngquant --force --skip-if-larger --output previews/"$f" -- previews/"$f"
done
```
