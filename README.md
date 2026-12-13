<div align="center">
  <h1>UAVx</h1>
  <h6>A Minimally Invasive Cyber-Physical Attack Emulation Platform for Uncrewed Aerial Vehicles (UAVs)</h6>
</div>

<p align="center">
  <img src="docs/images/UAVx_Conceptual_Overview.png" alt="Conceptual overview of UAVx" width="820">
</p>

**UAVx** emulates **wire-level cyber-physical attacks** against a UAV, with minimal physical integration and **no modification to the target's onboard software**.
Small hardware **interceptors** (Raspberry Pi Pico 2 / RP2350) are inserted in-line on each link between the flight controller (FC) and its peripherals (e.g., RC receiver, ESC, GPS, VTX) of the **Target of Evaluation (ToE)**, i.e., the UAV under test.
An **orchestrator** parses a scenario written in a **DSL** and drives the interceptors to **drop, scale, bias, delay, or replay** frames on the wire, while external ground-truth sensors (e.g., rotary encoders, power sensor) record what *physically* happens (independently of what the FC reports).

> **This repository accompanies the UAVx paper.** It contains the full source of the platform (orchestrator, interceptor firmware, DSL, scenarios, and supporting tools). 
> The raw evaluation datasets and the end-to-end reproduction pipeline are being prepared for the **DSN artifact-evaluation track** (cf. [Reproducing the paper](#reproducing-the-paper-results)).

## Demo

A video walkthrough of the platform and example attacks:

<p align="center">
  <a href="https://www.youtube.com/watch?v=L_UHsGb7qtE">
    <img src="https://img.youtube.com/vi/L_UHsGb7qtE/hqdefault.jpg" alt="UAVx demo video on YouTube" width="560">
  </a>
</p>

## Repository Map

| Path | What it is |
|---|---|
| [`uavx/`](uavx) | **Orchestrator** (Rust) and the **scenario DSL** (grammar + parser). Start here for the DSL reference and how to run a scenario → [`uavx/README.md`](uavx/README.md) |
| [`interceptors/`](interceptors) | **Interceptor firmware** for the RP2350 (Pico 2), one per link: [`crsf/`](interceptors/crsf), [`dshot/`](interceptors/dshot), [`ubx/`](interceptors/ubx), [`irc_tramp/`](interceptors/irc_tramp), plus shared [`common/`](interceptors/common) (C/C++ + PIO) |
| [`attack-scenarios/`](attack-scenarios) | Ready-to-run `.uavx` scenarios, grouped by protocol (`crsf/`, `dshot/`, `ubx/`, `irc_tramp/`), plus the `golden-run/` scenarios (A1–B3) and coordinated / state-triggered cross-layer scenarios |
| [`experiments/`](experiments) | Experiment definitions, per-experiment notes, and the analysis code behind the paper: [`security-tests/`](experiments/security-tests) (various attack campaigns), [`golden-run/`](experiments/golden-run) (attack-robustness characterization + [`analysis/`](experiments/golden-run/analysis) differential-analysis notebook), [`overhead-measurement/`](experiments/overhead-measurement) (measured with an oscilloscope) |
| [`rpm-power-draw-led/`](rpm-power-draw-led) | RP2350 firmware for the **external ground-truth sensors**: Rotary-encoder RPM and INA260 power draw (and the ToE-case activity LEDs) |
| [`rpm-power-telemetry/`](rpm-power-telemetry) | Service (Rust) that reads the ground-truth sensor stream over USB-CDC, writes RPM and power to InfluxDB, and re-publishes both as NDJSON on Unix domain sockets for live consumers |
| [`power-control/`](power-control) | Service (Rust) that switches the ToE's power supply via a Raspberry Pi GPIO (solid-state relay), controlled through JSON commands on a Unix domain socket |
| [`gamepad/`](gamepad), [`crsf-usb/`](crsf-usb) | Operator-side tooling: a logger for the operator's stick input (ground truth), and a CRSF stimulus generator that drives the ELRS TX with an **identical command profile** across golden and attack runs |
| [`mavlink/`](mavlink) | Logger for the flight controller's own MAVLink telemetry (attitude, HUD), for comparison with the external ground truth |
| [`influxdb-grafana/`](influxdb-grafana) | Docker Compose stack (InfluxDB 2 + Grafana) that stores all measurements and shows live dashboards |
| [`docs/`](docs) | Hardware and wiring notes, hard-case build, Betaflight configuration, the position-hold telemetry patch, and figures ([`docs/images/`](docs/images)) |

## System Architecture

UAVx is split into three blocks: The **operator system** (what a pilot sees, reconstructed from telemetry and video), the **ToE system** (the UAV under test, the in-line interceptors `I₁…Iₙ`, and the external ground-truth sensors), and the **engine** (parses a scenario and orchestrates the interceptors).

<p align="center">
  <img src="docs/images/UAVx_System_Architecture.png" alt="System architecture of UAVx" width="820">
</p>

## How it Works

Each interceptor runs in one of three modes:

| Mode | Behaviour |
|---|---|
| **passthrough** | transparent bit-level relay (default at boot; IRC Tramp: byte-level, half-duplex); no logging |
| **decode** | transparent relay **and** decodes/logs `received` telemetry |
| **attack** | store-and-forward: receive a frame, apply a primitive, recompute its checksum, re-transmit, and log `received` + `tampered` |

Supported links:

| Interface | Direction | Protocol |
|---|---|---|
| `crsf`  | RX → FC   | CRSF (RC channels) |
| `dshot` | FC → ESC  | DShot (motor commands) |
| `ubx`   | GPS → FC  | u-blox UBX (NAV-PVT) |
| `vtx`   | FC → VTX  | IRC Tramp |

The orchestrator identifies which interceptor sits on which link, optionally records a **golden baseline** during a `warmup`, then activates the attack descriptors over a keepalive'd USB-CDC control channel, per block within its `start`/`for` window or while its trigger holds.
On completion (or if the control channel times out) interceptors revert to passthrough.
All `received`/`tampered` telemetry and the external sensor data are logged for **offline analysis**.

## Scenario DSL

Attacks are declared in a small, declarative language.
A scenario is a single file with a `duration`, optional `warmup`, and one or more `attack` blocks (multiple blocks can run concurrently).

```uavx
scenario coordinated_dropout {
    duration 60s
    warmup   10s

    attack { target crsf.rx_to_fc      primitive drop   count 20 }        // withhold RC frames
    attack { target dshot.fc_to_esc1   primitive scale  magnitude 0.5 }   // halve motor-1 throttle
}
```

Primitives are `drop`, `scale`, `bias`, `delay`, and `replay`; blocks can be windowed (`start`/`for`) and gated on live `trigger` conditions (state-triggered attacks).
**The full DSL reference** (i.e., every target, field, primitive, selector, and trigger) is in [`uavx/README.md`](uavx/README.md#scenario-dsl), and examples are in [`attack-scenarios/`](attack-scenarios).

## Reproducing the Paper Results

The paper's figures and tables are produced from the recorded datasets by analysis code (Jupyter notebook, R plotting scripts) that **will be released with the dataset (DOI)**.
**Once the datasets are downloaded, no UAVx hardware is needed to regenerate the figures.**

- **Attack-robustness characterization (golden-run differential analysis):** `experiments/golden-run/analysis/` (Jupyter notebook; `pandas`/`numpy`/`matplotlib`).
- **Interception overhead:** `experiments/overhead-measurement/` (oscilloscope captures + plotting).
- **Security-testing figures:** per-experiment plotting scripts under `experiments/security-tests/`.

> **Data availability.** The `experiments/` folder (per-run documentation, the multi-GB raw capture logs, and the analysis and plotting code listed above) will be released with the dataset on an archival host (with a DOI) for the **DSN artifact-evaluation track**.
> The attack scenarios themselves are already in [`attack-scenarios/`](attack-scenarios).

## Hardware

The testbed is built from readily available COTS parts and housed in two portable cases (ToE case + operator case).
Interceptors are RP2350 (Pico 2) boards tapped in-line on the FC's peripheral links; external rotary encoders and an INA260 provide ground truth the FC cannot falsify (firmware in [`rpm-power-draw-led/`](rpm-power-draw-led), logged by [`rpm-power-telemetry/`](rpm-power-telemetry)), and the ToE's power is switched remotely by [`power-control/`](power-control). Wiring, the hard-case build, and the FC configuration are documented in [`docs/`](docs).

## Acknowledgments

We thank John Doe for his valuable contributions to [`power-control`](power-control) and [`rpm-power-telemetry`](rpm-power-telemetry).

## License

Released under the MIT License — see [`LICENSE`](LICENSE).
