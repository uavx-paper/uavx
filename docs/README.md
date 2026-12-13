# Documentation

This sub-folder documents how the UAVx testbed is built and configured.

| Path | Contents |
|---|---|
| [`hard-cases/`](hard-cases) | Overview of the two portable cases, the full **bill of materials**, and the cost breakdown |
| [`hard-cases/toe/`](hard-cases/toe) | **ToE case**: the UAV under test, which FC ports are intercepted, what runs on the ToE compute node, and the Fritzing **wiring diagram** |
| [`hard-cases/toe/speedybee-f405-v4/`](hard-cases/toe/speedybee-f405-v4) | Flight-controller setup: the Betaflight **CLI dump** and the optional **Position-Hold telemetry patch** |
| [`hard-cases/toe/speedybee-f405-v4/esp32/`](hard-cases/toe/speedybee-f405-v4/esp32) | How to access and dump the ESP32-C3 on the SpeedyBee F405 V4 |
| [`hard-cases/operator/`](hard-cases/operator) | **Operator case**: pilot-side hardware, ELRS Joystick Control configuration, and the data stack (InfluxDB, Grafana) |
| [`images/`](images) | Figures and photos used in the READMEs and the paper |

## Where to Start

- **Reproducing the configuration of the UAV:** [`hard-cases/toe/speedybee-f405-v4/`](hard-cases/toe/speedybee-f405-v4)
- **Building the cases:** [`hard-cases/`](hard-cases) (BOM), then the [ToE](hard-cases/toe) and [operator](hard-cases/operator) pages
- **Understanding the architecture:** the figures in [`images/`](images) and the [top-level README](../README.md)
