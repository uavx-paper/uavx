# IRC Tramp — Scale Power

- **Scenario:** [`irc_tramp_scale_power.uavx`](../../../../attack-scenarios/irc_tramp/irc_tramp_scale_power.uavx)
- **Input:** manual Betaflight control
- **Run:** warmup 12:07:35.571 · dispatch 12:07:46.531 · end 12:08:46.532

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Mean received vs tampered | [`irc_tramp_scale_power_mean/`](irc_tramp_scale_power_mean/): [query](irc_tramp_scale_power_mean/irc_tramp_scale_power_mean.flux) · [data](irc_tramp_scale_power_mean/irc_tramp_scale_power_mean.csv) | tampered/received ≈ scale magnitude |
| Scale ratio | [`irc_tramp_scale_power_ratio/`](irc_tramp_scale_power_ratio/): [query](irc_tramp_scale_power_ratio/irc_tramp_scale_power_ratio.flux) · [data](irc_tramp_scale_power_ratio/irc_tramp_scale_power_ratio.csv) | ~0.52 |
