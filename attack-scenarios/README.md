# Attack Scenarios

Ready-to-run scenarios written in the UAVx DSL (`.uavx`).
Each file is one self-contained, version-controllable experiment that the orchestrator ([`../uavx`](../uavx)) executes against the connected interceptors.

```sh
uavx --scenario attack-scenarios/crsf/crsf_scale_throttle_50.uavx --device /dev/crsf_interceptor --device /dev/dshot_interceptor --device ...
```

The DSL itself (targets, fields, primitives, selectors, triggers) is documented in [`../uavx/README.md`](../uavx/README.md#scenario-dsl).
Every file starts with a comment block that explains the scenario's intent and how to run it.

## Layout

| Folder / file | Contents |
|---|---|
| [`crsf/`](crsf) | RC link (RX → FC): `scale`, `bias`, `drop`, `delay`, `replay`, and the failsafe **latency sweep** |
| [`dshot/`](dshot) | Motor commands (FC → ESC): `scale`, `bias`, `drop`, `delay`, intermittent brown-out, sequential scaling, and the two-phase **throttle/RPM divergence** attacks |
| [`ubx/`](ubx) | GPS (GPS → FC): latitude `bias`, ground-speed `scale`, `drop`, `delay`, and the **position-hold** acceptance-boundary study (`gps_poshold_*`) |
| [`irc_tramp/`](irc_tramp) | VTX control (FC → VTX): power `scale`/`bias`, `drop`, `delay` |
| [`golden-run/`](golden-run) | The eight scenarios of the attack-robustness characterization (A1–A5 on CRSF, B1–B3 on DShot) |
| [`coordinated_dropout.uavx`](coordinated_dropout.uavx) | Cross-layer: drop RC frames **while** halving motor-1 throttle (simultaneous blocks) |
| [`coordinated_dropout_sequential.uavx`](coordinated_dropout_sequential.uavx) | The same two primitives in **sequence** (`start`/`for` windows) |
| [`coordinated_dropout_state_triggered.uavx`](coordinated_dropout_state_triggered.uavx) | Cross-layer attack **gated on live RC throttle** (state-triggered) |
| [`state_trigger.uavx`](state_trigger.uavx) | Minimal state-trigger example: scale motor 1 only while RC throttle exceeds a threshold |

## Golden-Run Scenarios

The `golden-run/` scenarios are meant to be driven by a **deterministic pilot input** so that reference and attack runs differ only by the attack.
Run the CRSF stimulus generator in parallel:

```sh
python crsf-usb/crsf_usb.py --profile golden --log-file run.log
```

Start the UAVx run so that its `warmup` ends near the start of the throttle staircase, and repeat each scenario at least five times.
Reference (attack-free) runs record the same input with all interceptors in decode mode (`uavx --decode-passthrough ...`).
The resulting data and analysis are in [`../experiments/golden-run`](../experiments/golden-run).

## Mapping to Experiments

Each scenario has a matching folder under [`../experiments/security-tests`](../experiments/security-tests) with the same name, which documents the run and its validated result. There are two exceptions:

- `ubx/gps_poshold_*` → one combined study in `security-tests/ubx/gps_pos_hold/`
- `golden-run/*` → [`../experiments/golden-run`](../experiments/golden-run)
