# CRSF — Latency Sweep

Ascending injected-latency probes to find the RC failsafe threshold.

- **Scenario:** [`crsf_latency_sweep.uavx`](../../../../attack-scenarios/crsf/crsf_latency_sweep.uavx)
- **Input:** time-varying stick input
- **Run:** warmup 16:48:36.722 · attack start 16:48:46.723 (GMT+2)
- **Raw data:** [`operator_groundtruth.csv`](operator_groundtruth.csv), [`toe_groundtruth.csv`](toe_groundtruth.csv), [`toe_interceptors.csv`](toe_interceptors.csv)
- **Plots:** [`plots/`](plots/)

**Note (failsafe count):** The data has 7 failsafe samples but **4 distinct failsafe events** (the 1500, 1600, 1700 and 2500 ms probes). Each event lasts long enough that the firmware's on-change + ~1 s heartbeat emits `!FS!` more than once (the 1500 probe once, the others twice). The plot collapses these into the 4 triggers.
