# CRSF — Drop 20 Frames

- **Scenario:** [`crsf_drop_20.uavx`](../../../../attack-scenarios/crsf/crsf_drop_20.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 12:54:48.927 · dispatch 12:54:58.930 · end 12:55:58.931

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Frames dropped (received vs delivered) | [`received_vs_delivered/`](received_vs_delivered/): [query](received_vs_delivered/received_vs_delivered.flux) · [data](received_vs_delivered/received_vs_delivered.csv) | 19 (1 not shown — query window did not capture the exact start) |
