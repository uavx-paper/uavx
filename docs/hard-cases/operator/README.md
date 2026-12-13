# Operator Case

The operator case is the pilot's side of UAVx.
It sends the RC commands to the UAV, shows the pilot what the UAV sees, and records the operator-side ground truth.

<p align="center">
  <img src="../../images/Operator_Case.png" alt="Operator case" width="400"/>
</p>

## Hardware

| Component | Purpose |
|---|---|
| ELRS RC transmitter module | sends RC commands to the UAV's receiver |
| Analog video receiver (VRX) | receives the UAV's FPV video |
| Pilot-view monitor | shows the FPV video and telemetry |
| Game controller | the pilot's sticks |
| Operator compute node (Raspberry Pi 5) | runs the software below |
| Panel I/O | external connectors on the case panel |

Part numbers and prices are in the [BOM](../README.md#bill-of-materials-bom).

## Software on the Operator Compute Node

| Component | Purpose |
|---|---|
| [ExpressLRS Joystick Control](https://github.com/kaack/elrs-joystick-control) | maps the game controller to RC channels and sends them through the ELRS TX |
| [`gamepad`](../../../gamepad) | logs the pilot's stick input to InfluxDB as ground truth |
| [`crsf-usb`](../../../crsf-usb) | replaces the pilot with a scripted, repeatable input (used for the golden runs) |
| [`influxdb-grafana`](../../../influxdb-grafana) | InfluxDB (storage) and Grafana (dashboards) for the operator-side data, via Docker Compose; the ToE compute node runs its own instance |

### ExpressLRS Joystick Control

[`inputs_config-2026-08-02T180511Z.json`](inputs_config-2026-08-02T180511Z.json) is the input mapping we used.
Import it in ExpressLRS Joystick Control to get the same axis, arm, and mode assignments.
The ELRS TX is addressed as `/dev/ranger` in this file; create a matching udev symlink or change the port after importing.

### InfluxDB & Grafana

```sh
cd influxdb-grafana
docker compose up -d
```

Before the first start, create the three secret files that `compose.yaml` expects next to it (`.env.influxdb2-admin-username`, `.env.influxdb2-admin-password`, `.env.influxdb2-admin-token`; they are git-ignored).
The organisation `uavx` and both buckets are created automatically.
InfluxDB is then reachable on port 8086 and Grafana on port 4000.
