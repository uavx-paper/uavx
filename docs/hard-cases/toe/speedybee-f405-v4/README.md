# SpeedyBee F405 V4 Flight Controller

Configuration of the ToE's flight controller (FC): Betaflight **4.6.0** on a SpeedyBee F405 V4.

## Restoring the Configuration

[`BTFL_cli_20260908_162203_SPEEDYBEEF405V4.txt`](BTFL_cli_20260908_162203_SPEEDYBEEF405V4.txt) is a full CLI `dump` of the FC as used in the experiments.
To apply it to another SpeedyBee F405 V4:

1. Flash Betaflight **4.6.0** for the `SPEEDYBEEF405V4` target (Betaflight Configurator → *Firmware Flasher*). To use the patch below, build and flash the patched firmware instead.
2. Open the *CLI* tab in Betaflight Configurator.
3. Paste the entire contents of the dump file. It is wrapped in `batch start` / `batch end`, so the commands are applied together.
4. Type `save` and press Enter. The FC stores the settings and reboots.

Then check in the *Ports*, *Receiver*, and *Motors* tabs that CRSF is on UART2, GPS on UART6, IRC Tramp on UART1, and the motor protocol is DShot600 (see [`../README.md`](../README.md#intercepted-links)).

> **Note.** Accelerometer calibration and motor direction depend on the individual build; recalibrate after restoring.

## Position-Hold Telemetry Patch (Optional)

To report the flight mode more precisely in the CRSF telemetry, we applied [`crsf_telemetry_position_hold.patch`](crsf_telemetry_position_hold.patch), based on Betaflight [PR #15687](https://github.com/betaflight/betaflight/pull/15687). With it, the FC reports when Position-Hold is active, which the CRSF interceptor records in the `flightmode` measurement during the GPS scenarios ([`attack-scenarios/ubx/gps_poshold_*.uavx`](../../../../attack-scenarios/ubx)).

The patch is **not required** to run any attack scenario; it only makes the Position-Hold → Position-Hold-Fail transition observable.

```sh
git clone https://github.com/betaflight/betaflight.git && cd betaflight
git checkout 4.6.0
git apply /path/to/crsf_telemetry_position_hold.patch
make configs             # fetch the board definitions
make SPEEDYBEEF405V4
```

## ESP32-C3

The board also carries an ESP32-C3 (for wireless configuration).
How to access it and dump its firmware is described in [`esp32/`](esp32).
