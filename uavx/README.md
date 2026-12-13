<div align="center">
  <h1>UAVx Orchestrator</h1>
</div>

## Overview

The **orchestrator** (this crate) parses a scenario written in the UAVx **DSL** and drives the interceptors to **drop, scale, bias, delay, or replay** frames on the wire, while logging both the original (`received`) and the manipulated (`tampered`) traffic.
For the overall architecture, the interceptor modes, and the supported links, see the [top-level README](../README.md#how-it-works).

## How it Works

1. The orchestrator opens each `--device` and performs an **identify handshake** so it knows which interceptor sits on which link.
2. During `warmup` (if specified in the scenario), targeted interceptors run in **decode** mode to record a **golden baseline**.
3. In the **attack** phase, the orchestrator sends each interceptor its attack descriptor(s) over a keepalive'd USB-CDC control channel, per block within its `start`/`for` window or while its trigger holds. `observe`-only interceptors stay in decode for the whole run.
4. On completion (or Ctrl-C), the orchestrator returns the interceptors to passthrough. If the control channel stays silent for 2 s (e.g., after an orchestrator crash), each interceptor reverts to passthrough on its own.
5. All `received`/`tampered` telemetry is written to **InfluxDB** for offline analysis.

Attack timing (`start`/`for` windows, trigger gating) is evaluated **on the host**:
The orchestrator re-evaluates the active blocks every 100 ms and sends the resulting descriptors to the interceptors, which only apply them.

## Crate Layout

| Path | Contents |
|---|---|
| `src/main.rs` | entry point |
| `src/cli_parser.rs` | command-line interface (`clap`) |
| `src/runtime.rs` | async runtime (`tokio`), logging, and signal handling |
| `src/orchestrator.rs` | DSL parsing (`pest`), target/primitive resolution, identify handshake, warmup/attack phases, windowed and triggered scheduling |
| `src/interceptor_reader.rs` | USB-CDC serial I/O: reads telemetry frames, sends control frames and keepalives |
| `crates/persistence/` | telemetry frame decoder (`frame.rs`, byte-compatible with [`../interceptors/common/telemetry.h`](../interceptors/common/telemetry.h)) and InfluxDB writer (`store.rs`) |
| `grammar/uavx.pest` | the DSL grammar |

## Build & Run

```bash
cargo build --release
cargo test -p uavx -p persistence   # DSL resolver and frame-decoding tests

# Run a scenario against the connected interceptors
uavx --scenario ../attack-scenarios/crsf/crsf_scale_throttle_50.uavx \
     --device /dev/crsf_interceptor --device /dev/dshot_interceptor \
     --device /dev/ubx_interceptor --device /dev/irc_tramp_interceptor

# Put interceptor in decode-passthrough (no attack) to record a baseline
uavx --decode-passthrough --device /dev/crsf_interceptor
```

| Flag | Description |
|---|---|
| `-s, --scenario <SCN>` | scenario to run |
| `-d, --decode-passthrough` | force all provided interceptors to decode-passthrough (ignores the scenario's attacks) |
| `--device <DEV>` | interceptor serial device (repeatable); falls back to the comma-separated `UAVX_DEVICES` environment variable |
| `-v, --version` | print version |

The order of `--device` arguments does not matter: the identify handshake determines which interceptor is on which link.

### InfluxDB

The connection is read from the environment (defaults shown):
`INFLUX_HOST=http://localhost:8086`, `INFLUX_ORG=uavx`, `INFLUX_BUCKET=interceptors`, and `authToken` (via a `.env` file).

| Measurement | Source |
|---|---|
| `crsf` | CRSF RC channels (`received`/`tampered`) |
| `rpm` | DShot motor commands, aggregated |
| `rpm_frame` | DShot per-frame events (used to detect dropped frames) |
| `gps` | UBX NAV-PVT fields |
| `vtx` | IRC Tramp commands |
| `flightmode` | FC flight mode from the CRSF telemetry line |

### Deploying on the Raspberry Pi 5

The orchestrator runs on the ToE compute node (Raspberry Pi 5, `aarch64`).
To cross-compile, install `aarch64-linux-gnu-gcc` (configured in `.cargo/config.toml`) and run:

```bash
rustup target add aarch64-unknown-linux-gnu
cargo build --release --target aarch64-unknown-linux-gnu
```

`Cargo.toml` also contains packaging metadata for [`cargo-deb`](https://github.com/kornelski/cargo-deb) and [`cargo-generate-rpm`](https://github.com/cat-in-136/cargo-generate-rpm).

## Scenario DSL

Attacks are declared in a small, declarative language.
A scenario is a single file; fields may appear in any order, and multiple `attack` blocks can run concurrently.

```uavx
scenario <name> {
    description "<text>"          // optional
    duration    <time>            // length of the attack phase (e.g., 60s)
    warmup      <time>            // baseline (decode-only) period before the attack (e.g., 10s)

    observe <interface>           // log an interface in decode-passthrough, no attack (repeatable)

    trigger <name> {              // optional: a named condition an attack can gate on
        source <path>
        when   <path> <cmp> <value>
    }

    attack {                      // one or more attack blocks
        target    <path>          // the link (and optional channel/field) to hit
        primitive <drop|scale|bias|delay|replay>
        magnitude <quantity>      // primitive-dependent (see below)
        apply_to  <all_frames | every <n> frames>   // default: all_frames
        count     <n>             // drop: number of frames to withhold
        start     <time>          // block offset within the attack phase (default 0)
        for       <time>          // block duration (default: to end of `duration`)
        when      <trigger>       // gate this block on a named trigger
    }
}
```

### Primitives

| Primitive | Effect | `magnitude` |
|---|---|---|
| `drop`   | withhold frames (no re-transmit) | — (use `count` and/or `apply_to`) |
| `scale`  | multiply the target value by a factor | factor (e.g., `0.5`) |
| `bias`   | add an offset in the field's native units | integer (e.g., `200`) |
| `delay`  | store-and-forward each frame later (adds latency) | time (e.g., `100ms`) |
| `replay` | capture one frame and re-transmit it in place of live traffic (freeze) | — |

`replay` is available on CRSF; `drop`, `scale`, `bias`, and `delay` are available on all links. Unsupported target/primitive pairs are rejected when the scenario is loaded. `delay` is capped at 5 s, because the interceptors' delay queues are bounded (CRSF: 64 frames, UBX: 16 frames).

### Targets

| Target | Direction | Protocol | Optional channel / field |
|---|---|---|---|
| `crsf.rx_to_fc` | RX → FC | CRSF (RC channels) | `.roll`, `.pitch`, `.throttle`, `.yaw`, `.aux1`, ..., `.aux12`, `.ch0`, ..., `.ch15` |
| `dshot.fc_to_esc1`, ..., `dshot.fc_to_esc4` | FC → ESC | DShot (motor commands) | — (motor 1, ..., motor 4 throttle) |
| `ubx.gps_to_fc` | GPS → FC | u-blox UBX (NAV-PVT) | `.lat`, `.lon`, `.height`, (`.alt`), `.gspeed` |
| `vtx.fc_to_vtx` | FC → VTX | IRC Tramp | — (set-power / set-frequency commands) |

Each interceptor manipulates only the direction listed above, i.e., the one carrying the attacker-relevant payload.
The CRSF interceptor also passively taps the reverse FC → RX telemetry line (for flight-mode capture), but that direction is observe-only and is **not** an attack target (i.e., only `crsf.rx_to_fc` is manipulated).

Add the third path segment to point `scale`/`bias` at one CRSF channel or UBX field (e.g., `crsf.rx_to_fc.throttle`); 
without it the interceptor's default field is used.
`drop`/`delay`/`replay` act on the whole frame. `pwm`, `gps`, and `tramp` are accepted as aliases for `dshot`, `ubx`, and `vtx`. 
A trigger's `when` condition, by contrast, must name a specific channel/field.

### Selectors and Scheduling

- `apply_to all_frames` (default) or `apply_to every <n> frames` (act on every *n*-th frame).
- `start`/`for` give each block its own window within the attack phase, so blocks can be staggered or overlapped (e.g., `start 0s for 20s`, then `start 20s for 20s`).

### Triggered (Conditional) Attacks

A `when <trigger>` reference makes a block fire only while a live condition on a source interface holds:

```uavx
scenario logic_bomb {
    duration 60s
    trigger armed {
        source crsf.rx_to_fc
        when   crsf.rx_to_fc.throttle > 1400
    }
    attack {
        target crsf.rx_to_fc.throttle
        primitive scale  magnitude 0.5
        when armed
    }
}
```

### Examples

Halve the throttle the FC receives, for the whole run:

```uavx
scenario crsf_scale_throttle_50 {
    duration 60s
    warmup   10s
    attack { target crsf.rx_to_fc.throttle  primitive scale  magnitude 0.5  apply_to all_frames }
}
```

Spoof the GPS latitude by +0.01° (~1.1 km):

```uavx
scenario ubx_lat_bias {
    duration 60s
    attack { target ubx.gps_to_fc.lat  primitive bias  magnitude 100000  apply_to all_frames }
}
```

Ready-to-run scenarios are located in [`../attack-scenarios/`](../attack-scenarios).
