# DShot — Bias ESC1 (+200)

- **Scenario:** [`dshot_bias.uavx`](../../../../attack-scenarios/dshot/dshot_bias.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 13:48:32.194 · dispatch 13:48:42.198 · end 13:49:42.199

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Commanded delta per motor | [`commanded_delta_per_motor/`](commanded_delta_per_motor/): [query](commanded_delta_per_motor/commanded_delta_per_motor.flux) · [data](commanded_delta_per_motor/commanded_delta_per_motor.csv) | m1 delta ≈ +200; m2/m3/m4 ≈ 0 (scoped to ESC1) |
| Sustained across the run | [`sustained_across_the_run/`](sustained_across_the_run/): [query](sustained_across_the_run/sustained_across_the_run.flux) · [data](sustained_across_the_run/sustained_across_the_run.csv) | (per-frame series) |
