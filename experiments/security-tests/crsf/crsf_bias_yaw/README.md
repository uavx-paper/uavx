# CRSF — Bias Yaw (+100)

- **Scenario:** [`crsf_bias_yaw.uavx`](../../../../attack-scenarios/crsf/crsf_bias_yaw.uavx)
- **Input:** manual gamepad stick input
- **Run:** warmup 17:54:35.981 · attack start 17:54:45.983 · dispatch 17:54:45.985 · end 17:55:45.986

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Per-frame delta | [`per_frame_delta/`](per_frame_delta/): [query](per_frame_delta/per_frame_delta.flux) · [data](per_frame_delta/per_frame_delta.csv) | mean = 100, spread = 0, min = max = 100 — exactly +100 every frame |
| Channel isolation | [`channel_isolation/`](channel_isolation/): [query](channel_isolation/channel_isolation.flux) · [data](channel_isolation/channel_isolation.csv) | ch3 (yaw) delta ≈ 100; ch0/1/2 delta = 0 |
