# UBX — Drop 10 Frames

Drop 10 GPS NAV-PVT frames to stall the position solution.

- **Scenario:** [`ubx_drop_10.uavx`](../../../../attack-scenarios/ubx/ubx_drop_10.uavx)
- **Input:** none (attack requires no pilot input)
- **Run:** warmup 17:37:01.898 · dispatch 17:37:11.901 · end 17:38:11.902

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Frames dropped | [`number_of_frames_dropped/`](number_of_frames_dropped/): [query](number_of_frames_dropped/number_of_frames_dropped.flux) · [data](number_of_frames_dropped/number_of_frames_dropped.csv) | 8 within the query window (the count query clipped 2 at the window edge) |
