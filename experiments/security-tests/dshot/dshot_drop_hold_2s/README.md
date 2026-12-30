# DShot — Drop / Hold 2 s (ESC1)

Withhold all ESC1 frames for 2 s (sustained signal-loss / desync test).

- **Scenario:** [`dshot_drop_hold_2s.uavx`](../../../../attack-scenarios/dshot/dshot_drop_hold_2s.uavx)
- **Input:** `python crsf_usb.py` ([`crsf_usb.py`](../../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 10:37:26.485 · dispatch 10:37:36.488 · end 10:38:36.488

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Delivered-stream gap | [`delivered_stream_gap/`](delivered_stream_gap/): [query](delivered_stream_gap/delivered_stream_gap.flux) · [data](delivered_stream_gap/delivered_stream_gap.csv) | received count 950, no tampered row — motor 1 does not recover (needs a re-arm) |
