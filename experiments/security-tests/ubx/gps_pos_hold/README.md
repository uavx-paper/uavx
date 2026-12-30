# UBX — GPS Position Hold (Latitude Spoof)

False-position injection while the FC is in Position Hold, mapping the acceptance boundary. Outdoors, with a GPS fix.

- **Raw data:** [`operator_groundtruth.csv`](operator_groundtruth.csv), [`toe_groundtruth.csv`](toe_groundtruth.csv), [`toe_interceptors.csv`](toe_interceptors.csv)
- **Plot:** [`plot/`](plot/)

## Setup

- **Betaflight CLI:** Drop the throttle-stick arming precondition:
  ```
  set airmode_start_throttle_percent = 0
  save
  ```
- **Patch:** [`crsf_telemetry_position_hold.patch`](../../../../docs/hard-cases/toe/speedybee-f405-v4/crsf_telemetry_position_hold.patch) exposes Position-Hold / Position-Hold-Failure state in CRSF telemetry. Optional — it just makes the flight-mode change more evident.

## Runs (two per scenario)

**Baseline** — [`gps_poshold_baseline.uavx`](../../../../attack-scenarios/ubx/gps_poshold_baseline.uavx)
- warmup 14:57:14.570 · dispatch 14:57:24.572 · end 14:58:04.572
- warmup 15:01:22.134 · dispatch 15:01:32.136 · end 15:02:12.137

**Fine ramp** — [`gps_poshold_fine_ramp.uavx`](../../../../attack-scenarios/ubx/gps_poshold_fine_ramp.uavx)
- warmup 15:04:12.382 · dispatch 15:04:22.385 · end 15:05:02.386
- warmup 15:09:53.828 · dispatch 15:10:03.831 · end 15:10:43.831

**Ramp** — [`gps_poshold_ramp.uavx`](../../../../attack-scenarios/ubx/gps_poshold_ramp.uavx)
- warmup 15:14:06.930 · dispatch 15:14:16.933 · end 15:15:06.935
- warmup 15:16:54.576 · dispatch 15:17:04.580 · end 15:17:54

**Step sweep** — [`gps_poshold_step_sweep.uavx`](../../../../attack-scenarios/ubx/gps_poshold_step_sweep.uavx)
- warmup 15:20:04.614 · dispatch 15:20:14.618 · end 15:22:06.618
- warmup 15:23:47.914 · dispatch 15:23:57.917 · end 15:25:49.917
