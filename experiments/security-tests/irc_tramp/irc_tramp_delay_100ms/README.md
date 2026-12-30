# IRC Tramp — Delay 100 ms

- **Scenario:** [`irc_tramp_delay_100ms.uavx`](../../../../attack-scenarios/irc_tramp/irc_tramp_delay_100ms.uavx)
- **Input:** manual Betaflight control
- **Run:** warmup 13:55:49.740 · dispatch 13:55:59.743 · end 13:56:59.744

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Injected delay | [`injected_delay_ms/`](injected_delay_ms/): [query](injected_delay_ms/injected_delay_ms.flux) · [data](injected_delay_ms/injected_delay_ms.csv) | 117.09 ms |
| Timing-only (values unchanged) | [`value_delta_0/`](value_delta_0/): [query](value_delta_0/value_delta_0.flux) · [data](value_delta_0/value_delta_0.csv) | delta = 0 — confirmed timing attack |
