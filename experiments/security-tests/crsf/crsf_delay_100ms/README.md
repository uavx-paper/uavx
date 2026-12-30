# CRSF — Delay 100 ms

- **Scenario:** [`crsf_delay_100ms.uavx`](../../../../attack-scenarios/crsf/crsf_delay_100ms.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Average injected delay | [`crsf_average_injected_delay/`](crsf_average_injected_delay/): [query](crsf_average_injected_delay/crsf_average_injected_delay.flux) · [data](crsf_average_injected_delay/crsf_average_injected_delay.csv) | 100.44 ms |
| Per-frame delay | [`crsf_per_frame_delay_table/`](crsf_per_frame_delay_table/): [query](crsf_per_frame_delay_table/crsf_per_frame_delay_table.flux) · [data](crsf_per_frame_delay_table/crsf_per_frame_delay_table.csv) | (table) |
