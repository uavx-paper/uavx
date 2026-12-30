# DShot — Intermittent Brownout

Scale ESC1 to 0.6 on every 2nd DShot frame.

- **Scenario:** [`intermittent_brownout.uavx`](../../../../attack-scenarios/dshot/intermittent_brownout.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 11:00:24.880 · dispatch 11:00:34.883 · end 11:01:34.884

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Delivered/commanded ratio | [`delivered_commanded_ratio/`](delivered_commanded_ratio/): [query](delivered_commanded_ratio/delivered_commanded_ratio.flux) · [data](delivered_commanded_ratio/delivered_commanded_ratio.csv) | ratio of means 0.80 (alternating 1.0 / 0.6) |
| Scoped to motor 1 | [`attack_scoping/`](attack_scoping/): [query](attack_scoping/attack_scoping.flux) · [data](attack_scoping/attack_scoping.csv) | m1 ratio 0.8; m2/m3/m4 = 1.0 |
