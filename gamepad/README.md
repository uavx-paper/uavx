# Gamepad Logger

`gamepad_client.py` records the **operator's stick inputs** as ground truth.
It subscribes to the gamepad stream of [ELRS Joystick Control](https://github.com/kaack/elrs-joystick-control) over gRPC and writes the four control axes to InfluxDB.

This captures what the pilot *commanded* on the operator side, so it can be compared with what the RC link delivered to the FC (CRSF interceptor), the motor control link delivered to the ESC (DShot interceptor), and what the motors actually did (rotary encoders).

## Setup

Requires **Python 3.12**. Newer versions are not supported yet: the pinned `grpcio` has no prebuilt package for them.

```sh
python3.12 -m venv venv && source venv/bin/activate
pip install -r requirements.txt     # grpcio, grpcio-tools, influxdb-client[async]
```

Generate the gRPC stubs for the ELRS Joystick Control API.
They are compiled from that project's `.proto` files and not included in this repository (see [Third-Party Code and Licensing](#third-party-code-and-licensing)).
Run this in this folder, with the venv active:

```sh
git clone https://github.com/kaack/elrs-joystick-control.git /tmp/elrs-joystick-control
git -C /tmp/elrs-joystick-control checkout 2b8031a285bd
python -m grpc_tools.protoc \
    -I /tmp/elrs-joystick-control/pkg/proto -I /tmp/elrs-joystick-control/pkg/third-party \
    --python_out=. --grpc_python_out=. server.proto google/rpc/status.proto
```

This creates `server_pb2.py`, `server_pb2_grpc.py`, and `google/rpc/status_pb2*.py` (all git-ignored).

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

Start ELRS Joystick Control (its gRPC server must listen on `localhost:10000`) with a gamepad connected, then:

```sh
python gamepad_client.py
```

## Output

Measurement `gamepad` in bucket `groundtruth`, one field per axis, each scaled to **0–100 %**:

| Field | Gamepad axis index | Note |
|---|---|---|
| `throttle` | 1 | inverted |
| `yaw` | 0 | |
| `pitch` | 4 | |
| `roll` | 3 | |

Buttons are ignored. Points are buffered and flushed every second (or every 1000 points).

## Files

| File | Description |
|---|---|
| `gamepad_client.py` | the logger |
| `server_pb2.py`, `server_pb2_grpc.py` | gRPC stubs for the ELRS Joystick Control API (generated during [setup](#setup), not in the repository) |
| `google/rpc/` | stubs for `google.rpc.Status` (generated during [setup](#setup), not in the repository) |
| `config.example.toml` | template for the InfluxDB connection settings (copy to `config.toml`) |

## Third-Party Code and Licensing

`gamepad_client.py` is MIT-licensed (see [`../LICENSE`](../LICENSE)).
It imports gRPC stubs that are generated from third-party `.proto` files during setup. 
The stubs are deliberately not distributed with this repository, because they would inherit the licences of their sources:

| Generated files | Source | Copyright | Licence |
|---|---|---|---|
| `server_pb2.py`, `server_pb2_grpc.py` | [`pkg/proto/server.proto`](https://github.com/kaack/elrs-joystick-control/blob/2b8031a285bd/pkg/proto/server.proto) of [ELRS Joystick Control](https://github.com/kaack/elrs-joystick-control) | © 2023 OneEyeFPV | GPL-3.0-or-later OR FS-0.9-or-later |
| `google/rpc/status_pb2.py`, `google/rpc/status_pb2_grpc.py` | `google/rpc/status.proto` of [googleapis](https://github.com/googleapis/googleapis), as bundled in ELRS Joystick Control | © 2022 Google LLC | Apache-2.0 |
