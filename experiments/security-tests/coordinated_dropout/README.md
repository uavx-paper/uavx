# Coordinated Dropout

- **Scenario:** [`coordinated_dropout.uavx`](../../../attack-scenarios/coordinated_dropout.uavx)
- **Input:** `python crsf_usb.py --flight-hold 70` ([`crsf_usb.py`](../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 09:05:31.175 · attack start 09:05:41.177 · end 09:06:41.180

## Validations

| Check | Query / Data | Result |
|---|---|---|
| CRSF frames dropped | [`crsf_dropcount/`](crsf_dropcount/): [query](crsf_dropcount/crsf_dropcount.flux) · [data](crsf_dropcount/crsf_dropcount.csv) | 20 dropped |
| Scale scoped to motor 1 | [`scale_motor_scoping/`](scale_motor_scoping/): [query](scale_motor_scoping/scale_motor_scoping.flux) · [data](scale_motor_scoping/scale_motor_scoping.csv) | m1 ≈ 0.5; m2/m3/m4 = 1.0 |
| Scale sustained over 60 s | [`scale_60s_duration/`](scale_60s_duration/): [query](scale_60s_duration/scale_60s_duration.flux) · [data](scale_60s_duration/scale_60s_duration.csv) | ratio 0.5 in every 5 s bin |
| Drop was a one-time burst | [`drop_crsf_one_time_burst/`](drop_crsf_one_time_burst/): [query](drop_crsf_one_time_burst/drop_crsf_one_time_burst.flux) · [data](drop_crsf_one_time_burst/drop_crsf_one_time_burst.csv) | first bin = 20, all later bins = 0 |
| Attack start matches log | [`coordination_attack_start/`](coordination_attack_start/): [query](coordination_attack_start/coordination_attack_start.flux) · [data](coordination_attack_start/coordination_attack_start.csv) | 09:05:41 = logged 09:05:41.177 |
| Attack end matches log | [`coordination_attack_end/`](coordination_attack_end/): [query](coordination_attack_end/coordination_attack_end.flux) · [data](coordination_attack_end/coordination_attack_end.csv) | 09:06:41 = logged 09:06:41.180 |

**Note (drop count):** The query window must start exactly at attack start. The 20 drops span only the first ~80 ms. During warmup (decode mode) a *delivered* frame produces the same signature as a drop (received present, tampered absent, since decode does no store-and-forward), so any warmup overlap inflates the count.
