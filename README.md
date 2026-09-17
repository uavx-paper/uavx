<div align="center">
  <h1>UAVx</h1>
  <h6>A Minimally Invasive Cyber-Physical Attack Emulation Platform for Uncrewed Aerial Vehicles (UAVs)</h6>
</div>

## Overview

UAVx emulates **wire-level attacks** on the internal buses of a UAV.
Small hardware **interceptors** (Raspberry Pi Pico) are inserted in-line on each link between the flight controller (FC) and its peripherals (e.g., the RC receiver, the ESCs, the GPS, and the video transmitter). 
A host **orchestrator** (this crate) reads a scenario written in a small DSL and drives the interceptors to **drop, scale, bias, delay, or replay** frames on the wire, while logging both the original (`received`) and the manipulated (`tampered`) traffic.

An interceptor runs in one of three modes:

| Mode | Behaviour |
|---|---|
| **passthrough** | transparent bit-level relay (default at boot); no logging |
| **decode** | transparent relay **and** decodes/logs `received` telemetry |
| **attack** | store-and-forward: receive a frame, apply a primitive, recompute its checksum, re-transmit, and log `received` + `tampered` |

Supported links:

| Interface | Direction | Protocol |
|---|---|---|
| `crsf`  | RX -> FC   | CRSF (RC channels) |
| `dshot` | FC -> ESC  | DShot (motor commands) |
| `ubx`   | GPS -> FC  | u-blox UBX (NAV-PVT) |
| `vtx`   | FC -> VTX  | IRC Tramp |

## How it works

1. The orchestrator opens each `--device` and performs an **identify handshake** so it knows which interceptor sits on which link.
2. During `warmup` (if specified in the attack artifact), targeted interceptors run in **decode** mode to collect a golden baseline.
3. In the **attack** phase, the orchestrator sends each interceptor its attack descriptor(s) over a keepalive'd USB-CDC control channel and holds them active for the scenario `duration`. `observe`-only interceptors stay in decode for the whole run.
4. On completion (or Ctrl-C / orchestrator crash -> control-channel timeout) interceptors revert to passthrough.
5. All `received`/`tampered` telemetry is written to **InfluxDB** for offline analysis.

## Build & run

```bash
cargo build --release

# Run a scenario against the connected interceptors
uavx --scenario ../attack-scenarios/crsf/crsf_scale_throttle_50.uavx \
     --device /dev/crsf_interceptor --device /dev/dshot_interceptor \
     --device /dev/ubx_interceptor --device /dev/irc_tramp_interceptor

# Put interceptor in decode-passthrough (no attack) to record a baseline
uavx --decode-passthrough --device /dev/crsf_interceptor
```

| Flag | Description |
|---|---|
| `-s, --scenario <FILE>` | scenario to run |
| `-d, --decode-passthrough` | force all provided interceptors to decode-passthrough (ignores the scenario's attacks) |
| `--device <PATH>` | interceptor serial device (repeatable) |
| `-v, --version` | print version |

InfluxDB connection is read from the environment (defaults shown):
`INFLUX_HOST=http://localhost:8086`, `INFLUX_ORG=uavx`, `INFLUX_BUCKET=interceptors`, and `authToken` (via a `.env` file).

## Scenario DSL

A scenario is one file. 
Fields may appear in any order.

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

`replay` is available on CRSF; `drop`, `scale`, `bias`, and `delay` are available on all links.

### Targets

| Target | Optional channel / field |
|---|---|
| `crsf.rx_to_fc` | `.roll`, `.pitch`, `.throttle`, `.yaw`, `.aux1`, ..., `.aux12`, `.ch0`, ..., `.ch15` |
| `dshot.fc_to_esc1`, ..., `dshot.fc_to_esc4` | — (motor 1, ..., motor 4 throttle) |
| `ubx.gps_to_fc` | `.lat`, `.lon`, `.height`, (`.alt`), `.gspeed` |
| `vtx.fc_to_vtx` | — (set-power / set-frequency commands) |

Each interceptor manipulates a **single direction** (i.e., the one carrying the attacker-relevant payload):
RC channels (RX->FC), motor commands (FC->ESC), the GPS solution (GPS->FC), and VTX control (FC->VTX). 
The CRSF interceptor also passively taps the reverse FC->RX telemetry line (for flight-mode capture), but that direction is observe-only and is **not** an attack target (i.e., only `crsf.rx_to_fc` is manipulated).

Add the third path segment to point `scale`/`bias` at one CRSF channel or UBX field (e.g., `crsf.rx_to_fc.throttle`); 
without it the interceptor's default field is used.
`drop`/`delay`/`replay` act on the whole frame. `pwm`, `gps`, and `tramp` are accepted as aliases for `dshot`, `ubx`, and `vtx`. 
A trigger's `when` condition, by contrast, must name a specific channel/field.

### Selectors and scheduling

- `apply_to all_frames` (default) or `apply_to every <n> frames` (act on every *n*-th frame).
- `start`/`for` give each block its own window within the attack phase, so blocks can be  staggered or overlapped (e.g. `start 0s for 20s`, then `start 20s for 20s`).

### Triggered (conditional) attacks

A `when <trigger>` reference makes a block fire only while a live condition on a source interface holds:

```
scenario logic_bomb {
    duration 60s
    trigger armed { source crsf.rx_to_fc; when crsf.rx_to_fc.throttle > 1400 }
    attack {
        target crsf.rx_to_fc.throttle
        primitive scale  magnitude 0.5
        when armed
    }
}
```

### Examples

Halve the throttle the FC receives, for the whole run:

```
scenario crsf_scale_throttle_50 {
    duration 60s
    warmup   10s
    attack { target crsf.rx_to_fc.throttle  primitive scale  magnitude 0.5  apply_to all_frames }
}
```

Spoof the GPS latitude by +0.01° (~1.1 km):

```
scenario ubx_lat_bias {
    duration 60s
    attack { target ubx.gps_to_fc.lat  primitive bias  magnitude 100000  apply_to all_frames }
}
```

Ready-to-run scenarios are located in [`../attack-scenarios/`](../attack-scenarios).

