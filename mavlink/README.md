# MAVLink Logger

`mavlink.py` records what the **flight controller itself reports** about its state. It reads the FC's MAVLink telemetry over a USB-serial adapter and writes attitude and HUD data to InfluxDB.

This is the FC's own view, which an attack can influence. Comparing it with the external ground truth (rotary encoders, power sensor) and the interceptor logs shows where the FC's picture of reality diverges from what physically happens.

## Wiring

Betaflight sends MAVLink telemetry on **UART3** of the ToE's flight controller (see the [FC port table](../docs/hard-cases/toe/README.md#intercepted-links)), at 115200 Bd as set in the [CLI dump](../docs/hard-cases/toe/speedybee-f405-v4). Connect UART3 TX to the RX of a USB-serial adapter (FT232RL, 3.3 V logic) and plug the adapter into the ToE compute node.

## Setup

Requires **Python 3.12**. Newer versions are not supported yet: the pinned `pymavlink` needs a C compiler and Python headers there.

```sh
python3.12 -m venv venv && source venv/bin/activate
pip install -r requirements.txt     # pymavlink, pyserial, influxdb-client[async]
```

Create your local config from the example and fill in the InfluxDB token. `config.toml` is git-ignored, so the token is never committed:

```sh
cp config.example.toml config.toml
```

```toml
[influx2]
url   = "http://localhost:8086"
org   = "uavx"
token = "<your-influxdb-token>"
```

## Usage

Run it from this folder, since `config.toml` is read from the working directory:

```sh
python mavlink.py --device /dev/ttyUSB0
```

The script waits for the FC's first heartbeat, then logs until it is stopped with Ctrl-C.

| Option | Default | Description |
|---|---|---|
| `--device` | (required) | serial device of the USB-serial adapter |
| `--baudrate` | `115200` | serial baud rate |
| `--rate` | `4` | stream rate (Hz) requested from the FC |
| `--source-system` | `255` | MAVLink system ID of this ground station |
| `--showmessages` | off | print every received MAVLink message (for debugging) |

## Output

Measurement `mavlink` in bucket `groundtruth` (created by [`influxdb-grafana`](../influxdb-grafana)), tagged `target=speedybee405v4`:

| MAVLink message | Fields |
|---|---|
| `ATTITUDE` | `roll`, `pitch`, `yaw` [rad], `rollspeed`, `pitchspeed`, `yawspeed` [rad/s] |
| `VFR_HUD` | `airspeed`, `groundspeed` [m/s], `heading` [°], `throttle` [%], `alt` [m], `climb` [m/s] |

Points are buffered and flushed every second (or every 1000 points). `HEARTBEAT` and `RC_CHANNELS_RAW` messages are received but not logged.

In the experiment exports, these points are part of `toe_groundtruth.csv`.
