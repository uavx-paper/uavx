# UBX — Delay 100 ms

Delay every GPS NAV-PVT frame by 100 ms.

- **Scenario:** [`ubx_delay_100ms.uavx`](../../../../attack-scenarios/ubx/ubx_delay_100ms.uavx)
- **Input:** none (attack requires no pilot input)
- **Run:** warmup 17:23:04.700 · dispatch 17:23:14.703 · end 17:24:14.704

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Injected delay | [`injected_delay/`](injected_delay/): [query](injected_delay/injected_delay.flux) · [data](injected_delay/injected_delay.csv) | ≈ 124 ms |
| Timing-only (values unchanged) | [`scoping_timing_only_attack/`](scoping_timing_only_attack/): [query](scoping_timing_only_attack/scoping_timing_only_attack.flux) · [data](scoping_timing_only_attack/scoping_timing_only_attack.csv) | delta = 0 |
