# DShot — Scale ESC1 50%

- **Scenario:** [`dshot_scale_50.uavx`](../../../../attack-scenarios/dshot/dshot_scale_50.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Per-frame ratio | [`dshot_scale_per_frame_ratio/`](dshot_scale_per_frame_ratio/): [query](dshot_scale_per_frame_ratio/dshot_scale_per_frame_ratio.flux) · [data](dshot_scale_per_frame_ratio/dshot_scale_per_frame_ratio.csv) | 0.50 (every forwarded frame halved) |
| Individual frames | [`dshot_scale_table/`](dshot_scale_table/): [query](dshot_scale_table/dshot_scale_table.flux) · [data](dshot_scale_table/dshot_scale_table.csv) | each row: tampered ≈ received / 2 |
| Scoped to ESC1 | [`dshot_scale_scoping/`](dshot_scale_scoping/): [query](dshot_scale_scoping/dshot_scale_scoping.flux) · [data](dshot_scale_scoping/dshot_scale_scoping.csv) | only port 0 (count 6,206); no rows for ports 1/2/3 |
