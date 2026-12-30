# IRC Tramp — Drop / Hold 2 s

Drop FC→VTX commands for 2 s so the VTX ignores set-power / set-frequency.

- **Scenario:** [`irc_tramp_drop_hold_2s.uavx`](../../../../attack-scenarios/irc_tramp/irc_tramp_drop_hold_2s.uavx)
- **Input:** manual Betaflight control
- **Run:** warmup 17:02:15.683 · dispatch 17:02:25.800 · end 17:03:25.801

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Dropped set-commands | [`dropped_set_commands/`](dropped_set_commands/): [query](dropped_set_commands/dropped_set_commands.flux) · [data](dropped_set_commands/dropped_set_commands.csv) | each row = a command the FC issued that never reached the VTX |
