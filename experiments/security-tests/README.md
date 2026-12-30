# Security Tests

Wire-level attack validations for the UAVx interceptors (CRSF, DShot, IRC Tramp, UBX/GPS) plus compound and state-triggered scenarios.

Each test folder contains the InfluxDB **Flux** query (`.flux`), its **CSV** export (`.csv`), and a `README.md` giving the run timing and the validated result.

**Signal convention:** `received` = original frame on the wire (golden); `tampered` = frame as forwarded after manipulation. Timestamps are local (GMT+2).

## CRSF — RC link (RX → FC)
| Scenario | Primitive | Validated result |
|---|---|---|
| [`crsf/crsf_scale_throttle_50`](crsf/crsf_scale_throttle_50/) | scale 0.5, throttle | delivered/received = 0.50; throttle only |
| [`crsf/crsf_bias_yaw`](crsf/crsf_bias_yaw/) | bias +100, yaw | +100 every frame; yaw (ch3) only |
| [`crsf/crsf_drop_20`](crsf/crsf_drop_20/) | drop 20 | 20 frames withheld (19 within query window) |
| [`crsf/crsf_delay_100ms`](crsf/crsf_delay_100ms/) | delay 100 ms | mean 100.44 ms; values unchanged |
| [`crsf/crsf_replay`](crsf/crsf_replay/) | replay / freeze | tampered held constant (172) for 60 s |
| [`crsf/crsf_latency_sweep`](crsf/crsf_latency_sweep/) | delay sweep | failsafe at the 1500/1600/1700/2500 ms probes |

## DShot — ESC command (FC → ESC)
| Scenario | Primitive | Validated result |
|---|---|---|
| [`dshot/dshot_scale_50`](dshot/dshot_scale_50/) | scale 0.5, ESC1 | per-frame ratio 0.50; ESC1 only |
| [`dshot/dshot_bias`](dshot/dshot_bias/) | bias +200, ESC1 | +200; ESC1 only |
| [`dshot/dshot_delay_100ms`](dshot/dshot_delay_100ms/) | delay 100 ms, ESC1 | mean 100.01 ms; values unchanged; ESC1 only |
| [`dshot/dshot_drop_hold_2s`](dshot/dshot_drop_hold_2s/) | drop for 2 s, ESC1 | delivered gap; motor 1 stops (latching) |
| [`dshot/intermittent_brownout`](dshot/intermittent_brownout/) | scale 0.6, every 2nd frame, ESC1 | ratio of means 0.80; ESC1 only |
| [`dshot/seq_scale_test`](dshot/seq_scale_test/) | sequential scale | factor steps 0.50 → 0.25 at the phase boundary |
| [`dshot/throttle_rpm_divergence_20`](dshot/throttle_rpm_divergence_20/) | scale ESC2 20% + drop ESC3 | commanded-vs-actual divergence; latching denial |
| [`dshot/throttle_rpm_divergence_50`](dshot/throttle_rpm_divergence_50/) | scale + drop | phase 2 dropped ≈ received |

## IRC Tramp — VTX control (FC → VTX)
| Scenario | Primitive | Validated result |
|---|---|---|
| [`irc_tramp/irc_tramp_scale_power`](irc_tramp/irc_tramp_scale_power/) | scale power | tampered/received ≈ 0.52 |
| [`irc_tramp/irc_tramp_bias_power`](irc_tramp/irc_tramp_bias_power/) | bias +50 | +50 on every command |
| [`irc_tramp/irc_tramp_delay_100ms`](irc_tramp/irc_tramp_delay_100ms/) | delay 100 ms | mean 117.09 ms; values unchanged |
| [`irc_tramp/irc_tramp_drop_hold_2s`](irc_tramp/irc_tramp_drop_hold_2s/) | drop for 2 s | set-commands dropped (never reached VTX) |

## UBX — GPS NAV-PVT (GPS → FC)
| Scenario | Primitive | Validated result |
|---|---|---|
| [`ubx/ubx_lat_bias`](ubx/ubx_lat_bias/) | bias +100000, latitude | +0.01° (≈ 1.11 km N); latitude only |
| [`ubx/ubx_scale_gspeed`](ubx/ubx_scale_gspeed/) | scale 0.5, ground speed | ratio of means ≈ 0.5; ground speed only |
| [`ubx/ubx_delay_100ms`](ubx/ubx_delay_100ms/) | delay 100 ms | mean ≈ 124 ms; values unchanged |
| [`ubx/ubx_drop_10`](ubx/ubx_drop_10/) | drop 10 | 8 within query window (edge clip) |
| [`ubx/gps_pos_hold`](ubx/gps_pos_hold/) | latitude spoof (baseline / fine-ramp / ramp / sweep) | position-hold acceptance-boundary study |

## Compound / state-triggered
| Scenario | Description | Validated result |
|---|---|---|
| [`coordinated_dropout`](coordinated_dropout/) | scale ESC1 + CRSF drop, simultaneous | both fire; drop is a one-time 20-frame burst |
| [`coordinated_dropout_sequential`](coordinated_dropout_sequential/) | scale (phase 1) then drop (phase 2) | correct sequencing; phase-2 total RC outage |
| [`coordinated_dropout_state_triggered`](coordinated_dropout_state_triggered/) | throttle-gated scale + drop | see folder (2 runs, plots) |
| [`state_trigger`](state_trigger/) | gated scale | ratio 0.35 while the gate is open |
