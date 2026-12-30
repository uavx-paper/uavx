# CRSF — Scale Throttle 50%

- **Scenario:** [`crsf_scale_throttle_50.uavx`](../../../../attack-scenarios/crsf/crsf_scale_throttle_50.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 13:21:01.090 · dispatch 13:21:11.093 · end 13:22:11.094

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Delivered/received throttle ratio | [`delivered_received_throttle_ratio/`](delivered_received_throttle_ratio/): [query](delivered_received_throttle_ratio/delivered_received_throttle_ratio.flux) · [data](delivered_received_throttle_ratio/delivered_received_throttle_ratio.csv) | 0.50 |
| Sustained over the whole run | [`sustained_over_the_whole_run/`](sustained_over_the_whole_run/): [query](sustained_over_the_whole_run/sustained_over_the_whole_run.flux) · [data](sustained_over_the_whole_run/sustained_over_the_whole_run.csv) | ~0.5 in every bin (not just on average) |
| Scoped to throttle (ch2) | [`attack_scoped_to_channel_2/`](attack_scoped_to_channel_2/): [query](attack_scoped_to_channel_2/attack_scoped_to_channel_2.flux) · [data](attack_scoped_to_channel_2/attack_scoped_to_channel_2.csv) | ratio ≈ 1.000 on ch0/1/3 |
