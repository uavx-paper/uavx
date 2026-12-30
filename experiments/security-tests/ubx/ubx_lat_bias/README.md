# UBX — Latitude Bias (+100000)

Bias the GPS latitude reported to the FC by +0.01° (≈ 1.11 km north).

- **Scenario:** [`ubx_lat_bias.uavx`](../../../../attack-scenarios/ubx/ubx_lat_bias.uavx)
- **Input:** none (attack requires no pilot input)
- **Run:** dispatch 17:55:40.513 · end 17:56:40.514

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Latitude delta | [`latitude_delta/`](latitude_delta/): [query](latitude_delta/latitude_delta.flux) · [data](latitude_delta/latitude_delta.csv) | +100000 on every frame (+0.01° ≈ +1.11 km N) |
| Scoped to latitude | [`attack_scoping_latitude/`](attack_scoping_latitude/): [query](attack_scoping_latitude/attack_scoping_latitude.flux) · [data](attack_scoping_latitude/attack_scoping_latitude.csv) | delta = 0 on all other fields (target `ubx.gps_to_fc.lat`) |
