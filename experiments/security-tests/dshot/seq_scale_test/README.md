# DShot — Sequential Scale

Two scale phases; the factor changes at the 20 s phase boundary.

- **Scenario:** [`seq_scale_test.uavx`](../../../../attack-scenarios/dshot/seq_scale_test.uavx)
- **Input:** `python crsf_usb.py --flight-hold 70` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Factor steps at phase boundary | [query](seq_scale_test.flux) · [data](seq_scale_test.csv) | ratio steps cleanly 0.50 → 0.25 at ~20 s |
