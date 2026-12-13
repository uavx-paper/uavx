# RPM and Power Telemetry

Service that collects UAVx's **external ground-truth measurements**. 
It reads the sensor stream of the board ([`../rpm-power-draw-led`](../rpm-power-draw-led)) over USB-CDC and:

- writes the per-motor **RPM** and the FC's **voltage / current / power** to **InfluxDB**, and
- re-publishes both streams live as **NDJSON on Unix domain sockets**, one socket per stream, for any number of local subscribers (e.g., dashboards).

A single task owns the serial device and dispatches frames by their magic byte.

## Layout

| Path | Contents |
|---|---|
| `rpm-power-telemetry/src/` | entry point and runtime (task orchestration, graceful shutdown) |
| `rpm-power-telemetry/crates/telemetry/` | serial reader and frame parser |
| `rpm-power-telemetry/crates/persistence/` | InfluxDB writer |
| `rpm-power-telemetry/crates/rpc/` | Unix-socket NDJSON fan-out |
| `rpm-power-telemetry/crates/cli/` | command-line interface |
| `rpm-measurement-shared/`, `power-measurement-shared/` | event types (`RpmEvent`, `PowerEvent`) shared with downstream consumers |

## Build

```sh
cd rpm-power-telemetry
cargo build --release
```

To cross-compile for the Raspberry Pi 5 (`aarch64`), install `aarch64-linux-gnu-gcc` (configured in `.cargo/config.toml`):

```sh
rustup target add aarch64-unknown-linux-gnu
cargo build --release --target aarch64-unknown-linux-gnu
```

## Usage

```sh
rpm-power-telemetry \
    --device /dev/ttyACM0 --baud-rate 115200 \
    --rpm-socket /tmp/rpm.sock --power-socket /tmp/power.sock \
    --host http://localhost:8086 --org uavx --bucket groundtruth
```

| Flag | Description |
|---|---|
| `-d, --device <DEV>` | serial device of the board that processes sensor data |
| `-b, --baud-rate <BAUD>` | baud rate |
| `-r, --rpm-socket <RPM_SOCK>` | Unix socket for the RPM stream |
| `-p, --power-socket <POW_SOCK>` | Unix socket for the power stream |
| `-H, --host <HOST>` | InfluxDB URL |
| `-o, --org <ORG>` | InfluxDB organisation |
| `-B, --bucket <BUCKET>` | InfluxDB bucket |
| `-v, --version` | print version |

The InfluxDB token is read from the `authToken` environment variable (a `.env` file in the working directory is loaded automatically):

```sh
authToken=<your-influxdb-token>
```

## Output

### InfluxDB

| Measurement | Fields |
|---|---|
| `rpm` | `m1`, `m2`, `m3`, `m4` (RPM per motor) |
| `power` | `voltage_v` [V], `current_a` [A], `power_w` [W] |

### Unix sockets

Each connected client receives one JSON object per line:

```sh
$ socat - UNIX-CONNECT:/tmp/rpm.sock
{"Read":{"m1":0.0,"m2":0.0,"m3":0.0,"m4":0.0,"timestamp":1764662400000000000}}
$ socat - UNIX-CONNECT:/tmp/power.sock
{"Read":{"voltage_v":24.1,"current_a":0.42,"power_w":10.1,"timestamp":1764662400000000000}}
```

`timestamp` is the host-side receive time in nanoseconds since the UNIX epoch (the time the frame was parsed, not sampled).
Slow subscribers that fall behind skip events rather than block the service.
