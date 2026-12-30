# IRC Tramp — Bias Power (+50)

- **Scenario:** [`irc_tramp_bias_power.uavx`](../../../../attack-scenarios/irc_tramp/irc_tramp_bias_power.uavx)
- **Input:** manual Betaflight control
- **Run:** warmup 13:32:48.352 · dispatch 13:32:58.517 · end 13:33:58.518

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Per-command delta | [`per_command_delta/`](per_command_delta/): [query](per_command_delta/per_command_delta.flux) · [data](per_command_delta/per_command_delta.csv) | +50 on every command |
