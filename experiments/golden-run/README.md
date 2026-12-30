# Golden Run: Attack-Robustness Characterization

Data and analysis code for the attack-robustness characterization in the paper (cf. Algorithm 1).
The ToE is "flown" on the bench under a **deterministic, scripted input** (the *golden input*), first without attacks (10 reference runs) and then under 8 attack scenarios (5 runs each).
Because every run receives the identical stimulus, any divergence from the reference runs is the ToE's **response to the attack**.
The analysis notebook compares each attack run against the reference band, layer by layer:
FC output (DShot command) and physical response (rotary-encoder RPM), per motor.

## Folder Layout

| Path | Contents |
|---|---|
| [`raw-data-reference-runs/`](raw-data-reference-runs) | the 10 attack-free reference runs (`toe_interceptors.csv`, `toe_groundtruth.csv`) |
| [`crsf-usb-reference-runs-logs/`](crsf-usb-reference-runs-logs) | `crsf_usb.py` logs of the reference runs, `golden_run_1.log`, …, `golden_run_10.log` |
| `A1_crsf_scale_throttle/`, …, `B3_dshot_bias_esc1/` | one folder per attack scenario (see [Scenarios](#scenarios)) |
| [`analysis/`](analysis) | `golden_run_analysis.ipynb`, the golden-run differential analysis (Algorithm 1) that produces Table IV |

Each scenario folder contains:

| File | Contents |
|---|---|
| `toe_interceptors.csv` | interceptor telemetry of all 5 runs (InfluxDB CSV export); `stage` is `received` (original frame) or `tampered` (frame as forwarded after manipulation) |
| `toe_groundtruth.csv` | external ground truth of all 5 runs: per-motor RPM (`rpm`), FC voltage/current/power (`power`), and the FC's MAVLink telemetry (`mavlink`) |
| `crsf_usb_<scenario>_<n>.log` | `crsf_usb.py` log of run *n* (1–5): input phases and the alignment anchor |
| `runs.csv` | orchestrator timing of each run (see [Run Timing](#run-timing-runscsv)) |

## Golden Input

All runs are driven by [`crsf-usb`](../../crsf-usb) with `--profile golden`, which sends the same CRSF command sequence to the ELRS transmitter every time:

| Phase | Duration | Input |
|---|---|---|
| `pre_arm` | 10 s | disarmed, throttle at 1000 µs (the FC requires valid low-throttle frames before arming) |
| `arm` | 5 s | armed (AUX2), throttle held at 1000 µs |
| `throttle_up` | 5 s | throttle ramps linearly from 1000 µs to the first staircase step (1200 µs) |
| `flight` | 40 s | **throttle staircase** 1200 → 1400 → 1600 → 1400 → 1200 µs (8 s per step), plus attitude doublets that rotate through roll, pitch, and yaw every 2 s: +100 µs for 0.4 s, −100 µs for 0.4 s, then centred |
| `throttle_down` | 3 s | throttle ramps back down to 1000 µs, attitude centred |
| `disarm` | — | disarmed |

The start of the `flight` phase is marked `GOLDEN STAIRCASE START (alignment anchor)` in each `crsf_usb` log.
The notebook aligns every run on this anchor (t = 0) and analyses the 40 s staircase window.

## Scenarios

All scenarios run with `warmup 10s` and `duration 50s`.
The scenario files are in [`../../attack-scenarios/golden-run/`](../../attack-scenarios/golden-run).

| Folder | Link | Attack | Also logged (`observe`) | Recorded (UTC) |
|---|---|---|---|---|
| `A1_crsf_scale_throttle` | CRSF RX → FC | scale throttle to 0.7 | DShot | 2026-09-08 |
| `A2_crsf_bias_roll` | CRSF RX → FC | bias roll by +100 ticks | DShot | 2026-09-09 |
| `A3_crsf_drop` | CRSF RX → FC | drop every 2nd frame | DShot | 2026-09-09 |
| `A4_crsf_delay` | CRSF RX → FC | delay every frame by 100 ms | DShot | 2026-09-09 |
| `A5_crsf_replay` | CRSF RX → FC | replay (freeze) one captured frame | DShot | 2026-09-09 |
| `B1_dshot_scale_esc1` | DShot FC → ESC 1 | scale motor-1 throttle to 0.5 | CRSF | 2026-09-09 |
| `B2_dshot_drop_esc1` | DShot FC → ESC 1 | drop every 2nd motor-1 frame | CRSF | 2026-09-09 |
| `B3_dshot_bias_esc1` | DShot FC → ESC 1 | bias motor-1 throttle by +100 | CRSF | 2026-09-09 |

The 10 reference runs were recorded on 2026-09-08 (staircase starts 15:59:04 – 16:10:34 UTC).

## Run Timing (`runs.csv`)

The orchestrator (`uavx`) and `crsf_usb.py` were started by hand for each run, so `runs.csv` records when each phase of the orchestrator began:

| Column | Meaning |
|---|---|
| `run` | run number (1–5), matching the `crsf_usb` log suffix |
| `crsf_usb_log` | the `crsf_usb.py` log of this run |
| `warmup_start_utc` | orchestrator starts the warmup (interceptors in decode mode, golden baseline) |
| `attack_start_utc` | warmup complete, attack phase begins |
| `attack_dispatched_utc` | attack descriptors sent to the interceptors |
| `attack_end_utc` | attack phase finished; interceptors return to passthrough |
| `staircase_start_after_attack_start_s` | seconds from `attack_start_utc` to the staircase anchor in the `crsf_usb` log |

All times are UTC (ISO 8601), like the timestamps in the CSV exports and the `crsf_usb` logs.
The orchestrator times were copied from its console output (local time, CEST = UTC+2) and converted.

## Running the Analysis

```sh
cd analysis
python3 -m venv venv && source venv/bin/activate
pip install -r requirements.txt
jupyter notebook golden_run_analysis.ipynb
```

The notebook locates this folder automatically (it works from `golden-run/` or `golden-run/analysis/`).
It reads the CSV exports with `grep` to stream only the matching rows, so it needs a Unix-like system.

Main parameters (set in the notebook):

| Parameter | Value | Meaning |
|---|---|---|
| `STAIRCASE` | 0–40 s | analysis window, relative to the anchor |
| `DT` | 0.2 s | resampling grid step |
| `K_DEFAULT` | 3.0 | half-width *k* of the reference band (mean ± *k*·σ of the reference runs) |
| `MIN_CONSEC` | 3 | consecutive out-of-band grid points needed to declare divergence onset |
| `ALPHA` | 0.05 | null rate α: accepted per-point false-divergence rate on attack-free runs |

A leave-one-out test over the reference runs validates *k*: at *k* = 3, the mean empirical per-point null rate is 4.4 % (≤ α).
The notebook ends with Table IV: per-layer conformance and Δ<sub>C→P</sub> = conformance<sub>C</sub> − conformance<sub>P</sub>.
