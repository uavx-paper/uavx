# CRSF — Replay / Freeze

- **Scenario:** [`crsf_replay.uavx`](../../../../attack-scenarios/crsf/crsf_replay.uavx)
- **Input:** manual stick input
- **Run:** warmup 17:23:03.457 · attack start 17:23:13.458 · dispatch 17:23:13.459 · end 17:24:13.460

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Freeze (spread per channel per stage) | [`spread_per_channel_per_stage/`](spread_per_channel_per_stage/): [query](spread_per_channel_per_stage/spread_per_channel_per_stage.flux) · [data](spread_per_channel_per_stage/spread_per_channel_per_stage.csv) | received spread > 0 on moved sticks; every tampered spread = 0 |
| Throttle: tampered vs received | [`throttle_tampered_vs_received/`](throttle_tampered_vs_received/): [query](throttle_tampered_vs_received/throttle_tampered_vs_received.flux) · [data](throttle_tampered_vs_received/throttle_tampered_vs_received.csv) | tampered flat; received tracks the throttle input |
| First vs last | [`first_vs_last/`](first_vs_last/): [query](first_vs_last/first_vs_last.flux) · [data](first_vs_last/first_vs_last.csv) | received 172 → 1811 (full range moved); tampered first = last = 172 (one value held for 60 s) |
