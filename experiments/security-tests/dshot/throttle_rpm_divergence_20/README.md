# DShot — Throttle/RPM Divergence (20%)

Phase 1: scale ESC2 throttle to 20%. Phase 2: drop ESC3 frames entirely. Demonstrates commanded-vs-actual divergence and a **latching denial** — the motor stays dead after the attack stops, until a human re-arms.

- **Scenario:** [`throttle_rpm_divergence_20.uavx`](../../../../attack-scenarios/dshot/throttle_rpm_divergence_20.uavx)
- **Input:** manual pilot stick
- **Raw data:**
  - [`pilot_gamepad_groundtruth.csv`](pilot_gamepad_groundtruth.csv) — pilot stick input (1-day InfluxDB export)
  - [`toe_groundtruth.csv`](toe_groundtruth.csv) — ToE ground truth (2 h export)
  - [`toe_interceptors.csv`](toe_interceptors.csv) — interceptor data (2 h export)
- **Plot:** [`plot/`](plot/) (figure, animation and the R scripts that produce them)

**Note (aggregate `rpm` vs `rpm_frame`):** The aggregate `rpm` emits all four motors' `dshot_tamp[p]` every 5 ms; on a dropped frame it keeps the last forwarded value (stale, ~400, never zero), so aggregate m3 tampered *flatlines* rather than dropping to 0 in phase 2. To show m3 actually reaching the ESC as zero, use the per-frame `rpm_frame`: a dropped frame emits `received` but no `tampered`, so pairing by `(port, seq)` and filling 0 where tampered is missing = "nothing reached the ESC" (plotted in panel 2, phase 2).
