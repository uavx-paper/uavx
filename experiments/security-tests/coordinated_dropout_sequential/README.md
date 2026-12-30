# Coordinated Dropout — Sequential

- **Scenario:** [`coordinated_dropout_sequential.uavx`](../../../attack-scenarios/coordinated_dropout_sequential.uavx)
- **Input:** `python crsf_usb.py --flight-hold 70` ([`crsf_usb.py`](../../../crsf-usb/crsf_usb.py))
- **Run:** warmup 13:44:33.543 · attack start 13:44:43.547 · end 13:45:43.549

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Scale scoped to motor 1 | [`scale_motor_scoping/`](scale_motor_scoping/): [query](scale_motor_scoping/scale_motor_scoping.flux) · [data](scale_motor_scoping/scale_motor_scoping.csv) | m1 ≈ 0.5; m2/m3/m4 = 1.0 |
| Phase 2 drops every frame (count 0) | [`every_frame_dropped_in_phase_2/`](every_frame_dropped_in_phase_2/): [query](every_frame_dropped_in_phase_2/every_frame_dropped_in_phase_2.flux) · [data](every_frame_dropped_in_phase_2/every_frame_dropped_in_phase_2.csv) | received > 0, tampered = 0 over the full 20 s — sustained RC outage |
| Phases run in order | [`sequencing/`](sequencing/): [query](sequencing/sequencing.flux) · [data](sequencing/sequencing.csv) | scale (P1) 01:44:43 → 01:45:03; drop (P2) 01:45:05 → 01:45:24 |
