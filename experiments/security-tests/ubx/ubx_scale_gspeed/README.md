# UBX — Scale Ground Speed (0.5)

Halve the reported GPS ground speed. Requires a GPS fix **and motion** (ground speed is ~0 at rest, and 0 × 0.5 = 0).

- **Scenario:** [`ubx_scale_gspeed.uavx`](../../../../attack-scenarios/ubx/ubx_scale_gspeed.uavx)
- **Input:** none (outdoors, moving, with a GPS fix)
- **Run:** warmup 18:14:52.098 · dispatch 18:15:02.101 · end 18:16:02.102

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Ratio of means | [`ratio_of_means/`](ratio_of_means/): [query](ratio_of_means/ratio_of_means.flux) · [data](ratio_of_means/ratio_of_means.csv) | ≈ 0.5 |
| Scoped to ground speed | [`scoping_to_ground_speed/`](scoping_to_ground_speed/): [query](scoping_to_ground_speed/scoping_to_ground_speed.flux) · [data](scoping_to_ground_speed/scoping_to_ground_speed.csv) | delta = 0 on the position fields |
