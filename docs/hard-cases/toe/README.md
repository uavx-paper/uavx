# ToE Case

The ToE case holds the **Target of Evaluation (ToE)**, i.e., the UAV under test, together with everything UAVx needs on the target side: the in-line interceptors, the external ground-truth sensors, and a compute node that runs the orchestrator.

<p align="center">
  <img src="../../images/ToE_Case.png" alt="ToE case" width="400"/>
  <img src="../../images/Close_Up.png" alt="Close-up of the ToE inside the case" width="400"/>
</p>

## The UAV

The ToE is a 5" quadcopter built around a **SpeedyBee F405 V4** flight controller (FC) and 4-in-1 ESC stack running [Betaflight](https://github.com/betaflight/betaflight) **4.6.0**. The full part list is in section 8 of the [BOM](../README.md#8-target-of-evaluation-toe-the-uav-under-test-excluded-from-platform-cost).

<p align="center">
  <img src="../../images/speedybee_quadcopter.png" alt="The fully built, flyable ToE quadcopter" width="400"/>
  <img src="../../images/FC_ESC.jpg" alt="SpeedyBee F405 V4 FC and ESC stack" width="400"/>
</p>

The FC configuration and the optional telemetry patch are in [`speedybee-f405-v4/`](speedybee-f405-v4).

## Intercepted Links

| FC port | Function | Betaflight setting | Interceptor |
|---|---|---|---|
| UART2 | Serial RX | `serialrx_provider = CRSF` | [CRSF](../../../interceptors/crsf) |
| UART6 | GPS (38400 Bd) | `gps_provider = UBLOX` | [UBX](../../../interceptors/ubx) |
| UART1 | VTX control | IRC Tramp | [IRC Tramp](../../../interceptors/irc_tramp) |
| Motor outputs | ESC | `motor_pwm_protocol = DSHOT600` | [DShot](../../../interceptors/dshot) |

UART3 (MAVLink telemetry) and UART5 (ESC sensor) are enabled but not intercepted. The interceptors' pinouts are listed in [`interceptors/README.md`](../../../interceptors/README.md#pinout).

## Software on the ToE Compute Node

The ToE compute node is a Raspberry Pi 5. It runs:

| Component | Purpose |
|---|---|
| [`uavx`](../../../uavx) | the orchestrator: runs attack scenarios against the interceptors |
| [`rpm-power-telemetry`](../../../rpm-power-telemetry) | logs RPM and power from the ground-truth sensor board ([`rpm-power-draw-led`](../../../rpm-power-draw-led)) |
| [`power-control`](../../../power-control) | switches the UAV's power supply via GPIO |
| [`mavlink`](../../../mavlink) | logs the FC's MAVLink telemetry (UART3, via a USB-serial adapter) |
| [`influxdb-grafana`](../../../influxdb-grafana) | InfluxDB (storage) and Grafana (dashboards) for all ToE-side data |

The services above write to the local InfluxDB (`http://localhost:8086`, org `uavx`): the orchestrator to bucket `interceptors`, the others to `groundtruth`. The operator compute node runs its own instance (see the [operator case](../operator/README.md#influxdb--grafana)).

## Wiring Diagram

The wiring of the ToE case is documented with [Fritzing](https://fritzing.org/):

- [`ToE_Hardcase_Wiring_schematic.pdf`](ToE_Hardcase_Wiring_schematic.pdf): the schematic as a PDF, readable without Fritzing.
- [`ToE_Hardcase_Wiring.fzz`](ToE_Hardcase_Wiring.fzz): the editable Fritzing project. The custom parts it uses are bundled in the file and credited below.

## Acknowledgments

- We thank Peter Van Epp (@vanepp) for providing the WAGO COMPACT splicing connector (221-412), (221-413), (221-415) [Fritzing parts](https://forum.fritzing.org/t/has-anyone-made-the-wago-221-lever-nuts-splicing-connectors/18189/3) and the [Raspberry Pi 5 Fritzing part](https://forum.fritzing.org/t/looking-for-raspberry-pi-5-fritzing-part/21511/2).
- We used Anthropic's Claude to generate Fritzing parts for the following components:
  - [Omron S8FS-G power supply](https://at.rs-online.com/web/p/din-schienen-netzteile/1666777)
  - [MEAN WELL XDR-480E power supply](https://at.rs-online.com/web/p/din-schienen-netzteile/0566870)
  - [Logilink UA0149 USB hub](https://shop.logilink.com/products/logilink-usb-3-0-hub-4-port-metall-gehause)
  - [LED strip](https://www.amazon.de/Tesfish-Wasserdicht-Vollfarbiger-Individuell-Adressierbarer/dp/B0F8VLYSF1/)
  - [Raspberry Pi Pico 2](https://www.raspberrypi.com/products/raspberry-pi-pico-2/) (adapted from [@vanepp's Raspberry Pi Pico 2W Fritzing part](https://forum.fritzing.org/t/raspberry-pi-pico-2w/27192/7))
  - [RadioMaster RP3 V2 ELRS LBT 2,4 Ghz Nano Receiver](https://n-factory.de/RX-Empfaenger_3)
  - [Matek M9N-5883 GPS GNSS & Kompass](https://n-factory.de/Matek-M9N-5883-GNSS-Kompass)
  - [SpeedyBee TX800](https://www.speedybee.com/speedybee-tx800/)
