# Experiments

Data, documentation, and analysis code for the three evaluation campaigns reported in the paper.
Each campaign is independent.

| Folder | Campaign | Paper |
|---|---|---|
| [`security-tests/`](security-tests) | **Security testing**: 27 attack experiments across the CRSF, DShot, IRC Tramp, and UBX interfaces, including coordinated and state-triggered cross-layer attacks | Fig. 7 |
| [`golden-run/`](golden-run) | **Attack-robustness characterization**: 10 attack-free reference runs and 8 attack scenarios × 5 runs under a deterministic input, compared with the golden-run differential analysis | Algorithm 1, Table IV |
| [`overhead-measurement/`](overhead-measurement) | **Interception overhead**: oscilloscope measurements of the propagation delay of each interceptor in passthrough, decode, and attack mode | Table III |

## Reproducing the results

All figures and tables are regenerated from the recorded data; no UAVx hardware is needed.
The small CSVs (including all overhead-measurement captures) are part of the repository; the large raw-data CSVs of `golden-run/` and `security-tests/` (35 files, 5.6 GB unpacked) are downloaded by a script.
Run the commands from the repository root.
The times were measured on an x86-64 machine with 22 threads and 32 GB RAM.

**1. Build the analysis environment** (about 2 min plus the download of the 0.9 GB base image, 2.1 GB on disk; needs [Podman](https://podman.io)):

```sh
podman build -t uavx-artifact .
```

**2. Fetch the data** (260 MB download, 5.6 GB on disk, about 1 min plus the download):

```sh
podman run --rm --userns=keep-id -v "$PWD":/uavx:z uavx-artifact experiments/fetch-data.sh
```

The script downloads `golden-run.tar.gz` and `security-tests.tar.gz` from the address in [`DATA_SOURCE`](DATA_SOURCE), checks them against [`DATA_SHA256SUMS`](DATA_SHA256SUMS), unpacks them into their folders, and checks every CSV against [`DATA_MANIFEST.sha256`](DATA_MANIFEST.sha256).
Running it again skips what is already in place; `--force` fetches again; `golden-run` or `security-tests` fetches one part only.
Expected output: `[golden-run] done (18 files)`, `[security-tests] done (17 files)`.

**3. Regenerate the figures and tables** (about 1 min, 1 GB RAM):

```sh
podman run --rm --userns=keep-id -v "$PWD":/uavx:z uavx-artifact experiments/reproduce.sh
```

Expected output: one `ok` line per step and `Finished in … s: 17 ok, 0 failed.`
Each step's console output is in `experiments/.logs/`.

`--userns=keep-id` runs the container as your user, so the files it writes belong to you; `:z` lets hosts with SELinux (e.g., Fedora) share the folder with the container.
Docker works as well: `docker build -f Containerfile -t uavx-artifact .`, then `docker run` with `--user "$(id -u):$(id -g)"` instead of `--userns=keep-id`.

| Paper result | Command | Output |
|---|---|---|
| Table III (interception overhead) | `reproduce.sh overhead` (no download needed) | `overhead-measurement/plots/*_measurement.csv` (the Δt values) and the overhead figures |
| Table IV (golden-run differential analysis) | `reproduce.sh golden-run` | `golden-run/analysis/golden_run_analysis.reproduced.ipynb` (Table IV is the output of the cell "Algorithm 1, lines 23-25") |
| Fig. 7a–d (security tests) | `reproduce.sh security-tests` | the PDFs in the four plot folders listed under [Security tests](#security-tests) |

**Checking the results.**
The R scripts overwrite the committed figures and `*_measurement.csv` files, so `git status` and `git diff` show any difference; the `*_measurement.csv` files are expected to be unchanged.
Figures can differ from the committed ones in a few anti-aliased pixels, depending on the cairo and FreeType versions.
The notebook's text outputs are expected to match those of the committed `golden_run_analysis.ipynb`.

**Quick check** (about 1 min, no download): steps 1 and 3 with `experiments/reproduce.sh overhead` regenerate Table III.

**Without Podman:** install R (tested with 4.6) with `install.packages(c("ggplot2", "scales", "patchwork"))`, Python (tested with 3.12 and 3.14) with `pip install -r golden-run/analysis/requirements.txt`, and the fonts Nimbus Sans and Noto Sans (without them, the figures use other fonts); then run `experiments/fetch-data.sh` and `experiments/reproduce.sh` directly.
These need `bash`, `curl` or `wget`, `tar`, and `sha256sum` or `shasum`.

## Security tests

One folder per scenario (grouped by protocol), each with the InfluxDB query (`.flux`), its CSV export, and a `README.md` stating the run timing and the validated result. The overview table is in [`security-tests/README.md`](security-tests/README.md).

The four cases shown in the paper have R plotting scripts next to their data:

| Figure | Folder |
|---|---|
| Fig. 7a — Throttle divergence | `security-tests/dshot/throttle_rpm_divergence_20/plot/` |
| Fig. 7b — State-triggered attack | `security-tests/coordinated_dropout_state_triggered/plots/` |
| Fig. 7c — GPS position-hold dropout | `security-tests/ubx/gps_pos_hold/plot/` |
| Fig. 7d — CRSF latency sweep | `security-tests/crsf/crsf_latency_sweep/plots/` |

## Golden run

| Path | Contents |
|---|---|
| `raw-data-reference-runs/` | the 10 attack-free reference runs |
| `crsf-usb-reference-runs-logs/` | `crsf_usb.py` logs of the reference runs (alignment anchors) |
| `A1_…`–`A5_…/`, `B1_…`–`B3_…/` | one folder per attack scenario: 5 runs of data, the matching `crsf_usb` logs, and `runs.csv` (orchestrator timing per run, UTC) |
| [`analysis/`](golden-run/analysis) | `golden_run_analysis.ipynb`, the implementation of the golden-run differential analysis (Algorithm 1) that produces Table IV |

Details (input profile, scenarios, run timing, analysis parameters) are in [`golden-run/README.md`](golden-run/README.md). The scenarios are in [`../attack-scenarios/golden-run`](../attack-scenarios/golden-run); the input was generated with [`../crsf-usb`](../crsf-usb) (`--profile golden`).

To explore the notebook interactively (after fetching the data):

```sh
cd golden-run/analysis
python -m venv venv && source venv/bin/activate
pip install -r requirements.txt
jupyter notebook golden_run_analysis.ipynb
```

## Overhead measurement

`data/` holds the oscilloscope captures, numbered by measurement (e.g., `0-ubx-passthrough`, `6-crsf-scale-throttle-50`). `plots/` contains one R script per measurement plus its extracted CSV and rendered figure. See [`overhead-measurement/README.md`](overhead-measurement/README.md) for the method.

## Data format

Runs exported from InfluxDB share a common layout:

| File | Contents |
|---|---|
| `toe_interceptors.csv` | interceptor telemetry; the `stage` column is `received` (original frame on the wire) or `tampered` (frame as forwarded after manipulation) |
| `toe_groundtruth.csv` | external sensors: per-motor RPM from the rotary encoders and FC voltage/current/power from the INA260; plus the FC's own MAVLink telemetry (measurement `mavlink`) |
| `operator_groundtruth.csv` | operator-side stick input (where recorded) |
| `*.log` | `crsf_usb.py` phase logs, used to align runs |

Timestamps in the security-test READMEs are local time (GMT+2); the golden-run `runs.csv` files are in UTC.

## Data availability and license

The large raw-data CSVs are not stored in this repository; [`fetch-data.sh`](fetch-data.sh) downloads them (see [Reproducing the results](#reproducing-the-results)).
During paper review they are attached to the repository's GitHub release; for the artifact evaluation they will be archived on Zenodo with a DOI.
The data in `experiments/` is licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the code is under the MIT License ([`../LICENSE`](../LICENSE)).
