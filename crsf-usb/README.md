# CRSF-USB: Scripted Pilot Input

`crsf_usb.py` generates CRSF RC-channel frames and sends them to an ExpressLRS (ELRS) transmitter module over USB serial.
It replaces a human pilot with a **repeatable command profile**: it arms the FC, flies a scripted throttle profile, and disarms.

This is what makes the golden-run comparison possible.
Every reference and attack run receives the identical input, so differences in the ToE's response are attributable to the attack rather than pilot variance.

## Setup

Requires **Python 3.12**, the version all three Python tools (`crsf-usb`, `gamepad`, `mavlink`) are tested with.

```sh
python3.12 -m venv venv && source venv/bin/activate
pip install -r requirements.txt     # pyserial, crsf-parser
```

The ELRS TX must accept CRSF over its USB serial port.

## Usage

```sh
# Golden-run stimulus (use for all reference and attack runs)
python crsf_usb.py --profile golden --log-file run.log

# Simple flight profile: hold a steady throttle for 60 s
python crsf_usb.py --profile flight --flight-throttle 1600 --flight-hold 60
```

Each run goes through: pre-arm → arm → ramp up → **flight phase** → ramp down → disarm.

| Profile | Flight phase |
|---|---|
| `flight` (default) | hold `--flight-throttle` for `--flight-hold` seconds |
| `golden` | a throttle **staircase** (default 20 → 40 → 60 → 40 → 20 %, 8 s per step = 40 s) with interleaved roll / pitch / yaw **doublets** |

## Options

| Option | Default | Description |
|---|---|---|
| `--port` | `$ELRS_SERIAL_PORT` or `/dev/ttyUSB1` | serial device of the ELRS TX |
| `--baud` | `$ELRS_BAUD_RATE` or `115200` | serial baud rate |
| `--profile` | `flight` | `flight` or `golden` |
| `--flight-throttle` | `1600` | steady throttle in the `flight` profile (CRSF µs, 1000–2000) |
| `--flight-hold` | `15.0` | seconds to hold the steady throttle |
| `--staircase` | `20,40,60,40,20` | golden: throttle levels in % |
| `--step-dur` | `8.0` | golden: seconds per staircase level |
| `--doublet-period` | `2.0` | golden: seconds between successive doublets (roll → pitch → yaw) |
| `--doublet-width` | `0.4` | golden: seconds per half-doublet |
| `--doublet-amp` | `20.0` | golden: doublet amplitude, % of full stick deflection |
| `--log-file` | stdout only | append timestamped phase transitions to a file |

## Alignment anchor

With `--log-file`, every phase transition is logged with a UTC timestamp.
In the golden profile the start of the staircase is marked `GOLDEN STAIRCASE START (alignment anchor)`.
The golden-run analysis ([`../experiments/golden-run/analysis`](../experiments/golden-run/analysis)) parses this marker to align all runs on a common time axis; the per-run logs are kept next to the data (e.g., `experiments/golden-run/crsf-usb-reference-runs-logs/`).
