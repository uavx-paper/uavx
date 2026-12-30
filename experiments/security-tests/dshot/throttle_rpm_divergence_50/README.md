# DShot — Throttle/RPM Divergence (50%)

- **Scenario:** [`throttle_rpm_divergence_50.uavx`](../../../../attack-scenarios/dshot/throttle_rpm_divergence_50.uavx)
- **Input:** `python crsf_usb.py --flight-hold 70` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Delivered dropped per window | [query](tampered_dropped_per_window.flux) · [data](tampered_dropped_per_window.csv) | phase 2: tampered collapses to 0 while received keeps flowing (~950/window), so dropped ≈ received |
