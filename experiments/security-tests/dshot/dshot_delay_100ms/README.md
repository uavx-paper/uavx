# DShot — Delay 100 ms (ESC1)

- **Scenario:** [`dshot_delay_100ms.uavx`](../../../../attack-scenarios/dshot/dshot_delay_100ms.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Average injected delay | [`dshot_average_injected_delay/`](dshot_average_injected_delay/): [query](dshot_average_injected_delay/dshot_average_injected_delay.flux) · [data](dshot_average_injected_delay/dshot_average_injected_delay.csv) | 100.01 ms |
| Per-frame delay | [`dshot_per_frame_delay_table/`](dshot_per_frame_delay_table/): [query](dshot_per_frame_delay_table/dshot_per_frame_delay_table.flux) · [data](dshot_per_frame_delay_table/dshot_per_frame_delay_table.csv) | (table) |
| Value preserved (timing-only) | [`dshot_delay_value_preserved/`](dshot_delay_value_preserved/): [query](dshot_delay_value_preserved/dshot_delay_value_preserved.flux) · [data](dshot_delay_value_preserved/dshot_delay_value_preserved.csv) | 1 (values unchanged) |
| Scoped to ESC1 | [`dshot_delay_scoping/`](dshot_delay_scoping/): [query](dshot_delay_scoping/dshot_delay_scoping.flux) · [data](dshot_delay_scoping/dshot_delay_scoping.csv) | only port 0 appears |
