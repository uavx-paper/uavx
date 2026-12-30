# State Trigger

Gated scale — tampering applies only while the trigger condition (throttle above the gate) holds.

- **Scenario:** [`state_trigger.uavx`](../../../attack-scenarios/state_trigger.uavx)
- **Input:** manual stick input
- **Run:** warmup 17:47:08.102 · attack start 17:47:18.103 · end 17:48:18.106
- **Raw data:** [`toe_groundtruth.csv`](toe_groundtruth.csv), [`toe_interceptors.csv`](toe_interceptors.csv), [`operator_groundtruth.csv`](operator_groundtruth.csv)

## Validations

| Check | Query / Data | Result |
|---|---|---|
| Scale applied while gate open | [`scale_ratio/`](scale_ratio/): [query](scale_ratio/scale_ratio.flux) · [data](scale_ratio/scale_ratio.csv) | ratio = 0.35 |
| Gate tracks throttle | [`state_trigger_bins/`](state_trigger_bins/): [query](state_trigger_bins/state_trigger_bins.flux) · [data](state_trigger_bins/state_trigger_bins.csv) | every empty `scale_frames` bin has throttle below the gate (172, 201, 914, 992, 229, 235, 183, 1092, 468); tampering follows the throttle |
