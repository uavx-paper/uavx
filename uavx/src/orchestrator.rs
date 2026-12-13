use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use persistence::frame::{ATK_FIELD_DEFAULT, AttackDesc, frame_type, primitive, selector};
use persistence::store::{Store, StoreError};
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;
use strum::EnumString;
use thiserror::Error;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, trace, warn};

use crate::interceptor_reader::{
    Gate, GateCmp, SignalStore, WindowedDesc, identify_devices, run_attack_sessions, run_readers,
    run_signal_tracker,
};
use crate::runtime::Mode;

/// Default attack duration when a scenario does not specify one.
const DEFAULT_ATTACK_DURATION: Duration = Duration::from_secs(60);

/// Broadcast channel capacity between the serial readers and the store.
const EVENT_CHANNEL_CAPACITY: usize = 1024;

#[derive(Error, Debug)]
pub enum OrchestratorError {
    #[error("The path to the scenario file was not provided.")]
    ScenarioPath,
    #[error("failed to read scenario file `{path}`: {source}")]
    ReadScenario {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse scenario file: {0}")]
    Parse(#[from] Box<pest::error::Error<Rule>>),

    #[error("invalid scenario `{scenario}`: {message}")]
    Validation { scenario: String, message: String },

    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Parser)]
#[grammar = "../grammar/uavx.pest"]
struct ScenarioParser;

// Comparators are not word-like, so each variant carries its literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString)]
enum Comparator {
    #[strum(serialize = ">")]
    Gt,
    #[strum(serialize = "<")]
    Lt,
    #[strum(serialize = ">=")]
    Ge,
    #[strum(serialize = "<=")]
    Le,
    #[strum(serialize = "==")]
    Eq,
    #[strum(serialize = "!=")]
    Ne,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Quantity(String),
    Bool(bool),
}

#[derive(Debug, Default)]
struct Scenario {
    name: String,
    description: Option<String>,
    duration: Option<String>,
    /// Baseline (decode-only) period before the attack starts.
    warmup: Option<String>,
    /// Interfaces to log in decode-passthrough for the whole run (no attack).
    observe: Vec<String>,
    triggers: Vec<Trigger>,
    attacks: Vec<Attack>,
}

#[derive(Debug, Default)]
struct Trigger {
    name: String,
    source: Option<String>,
    condition: Option<Condition>,
}

#[derive(Debug, Clone, PartialEq)]
struct Condition {
    signal: String, // dotted path, e.g. "channel.throttle"
    comparator: Comparator,
    value: Value,
}

#[derive(Debug, Default)]
struct Attack {
    // Operational binding & parameters.
    target: Option<String>,
    primitive: Option<String>,
    magnitude: Option<String>, // quantitative, e.g. "100ms"
    apply_to: Option<String>,
    // Activation & repetition.
    when: Option<String>, // referenced trigger name
    count: Option<u64>,
    // Per-attack scheduling window (offsets within the attack phase).
    start: Option<String>, // e.g., "15s"; default 0
    hold: Option<String>,  // `for` duration; default: to end of scenario duration
}

/// Implementation struct of the orchestrator.
pub struct Orchestrator {
    scenario_path: Option<PathBuf>,
    mode: Mode,
    /// Serial devices to read decoded interceptor telemetry from (decode mode).
    devices: Vec<PathBuf>,
}

impl Orchestrator {
    pub fn new(
        scenario_path: Option<PathBuf>,
        mode: Mode,
        devices: Vec<PathBuf>,
    ) -> Result<Self, OrchestratorError> {
        trace!(
            "Creating new orchestrator instance [scenario_path={:?}, mode={:?}, devices={:?}].",
            scenario_path, mode, devices
        );
        Ok(Self {
            scenario_path,
            mode,
            devices,
        })
    }

    /// Builds the persistence store from the environment (`.env` supported via the store's own `dotenv` load for `authToken`).
    fn build_store() -> Result<Store, OrchestratorError> {
        let host =
            std::env::var("INFLUX_HOST").unwrap_or_else(|_| "http://localhost:8086".to_string());
        let org = std::env::var("INFLUX_ORG").unwrap_or_else(|_| "uavx".to_string());
        let bucket = std::env::var("INFLUX_BUCKET").unwrap_or_else(|_| "interceptors".to_string());
        Ok(Store::new(bucket, host, org)?)
    }

    /// Runs the decode-passthrough ingestion pipeline: serial readers feed a broadcast channel that the store drains into the time-series database.
    async fn run_decode_passthrough(
        &self,
        cancel: CancellationToken,
    ) -> Result<(), OrchestratorError> {
        if self.devices.is_empty() {
            warn!(
                "decode-passthrough mode selected but no interceptor devices configured; \
                 pass --device <path> or set UAVX_DEVICES. Nothing to ingest."
            );
            return Ok(());
        }

        let store = Self::build_store()?;
        let (tx, rx) = broadcast::channel(EVENT_CHANNEL_CAPACITY);

        let store_cancel = cancel.clone();
        let store_task = tokio::spawn(async move { store.start(rx, store_cancel).await });

        info!(
            "decode-passthrough ingestion started for {} device(s)",
            self.devices.len()
        );
        // Returns once all reader tasks stop (i.e. on cancellation).
        run_readers(self.devices.clone(), tx, cancel).await;

        match store_task.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(OrchestratorError::Store(e)),
            Err(e) => {
                warn!("store task join error: {e}");
                Ok(())
            }
        }
    }

    /// Executes the parsed scenario(s):
    /// identifies the interceptors, dispatches each attack to the right device, runs for the scenario `duration`, then reverts everything to passthrough.
    async fn run_attack(
        &self,
        scenarios: &[Scenario],
        cancel: CancellationToken,
    ) -> Result<(), OrchestratorError> {
        if self.devices.is_empty() {
            warn!(
                "attack mode selected but no interceptor devices configured; \
                 pass --device <path> or set UAVX_DEVICES."
            );
            return Ok(());
        }

        let kind_map = identify_devices(&self.devices).await;
        if kind_map.is_empty() {
            warn!("no interceptors answered IDENTIFY; cannot dispatch attacks.");
            return Ok(());
        }

        // Resolve every attack to a descriptor + scheduling window, grouped by target device.
        // Each block runs only during its `[start, end)` window within the attack phase, so blocks can overlap, stagger, or gap.
        let mut sessions: HashMap<PathBuf, Vec<WindowedDesc>> = HashMap::new();
        let mut observe_set: HashSet<PathBuf> = HashSet::new();
        let mut duration = DEFAULT_ATTACK_DURATION;
        let mut warmup: Option<Duration> = None;
        // Trigger name -> its condition, for `when`-gated attacks (flattened across scenarios like the attacks themselves).
        let trigger_conds: HashMap<&str, Option<&Condition>> = scenarios
            .iter()
            .flat_map(|s| s.triggers.iter())
            .map(|t| (t.name.as_str(), t.condition.as_ref()))
            .collect();
        for scenario in scenarios {
            if let Some(d) = scenario.duration.as_deref().and_then(parse_duration) {
                duration = d;
            }
            if let Some(w) = scenario.warmup.as_deref().and_then(parse_duration) {
                warmup = Some(w);
            }
            // `observe <target>`: log this interface in decode-passthrough (no attack).
            for target in &scenario.observe {
                match observe_target_kind(target) {
                    Some(kind) => match kind_map.get(&kind) {
                        Some(dev) => {
                            observe_set.insert(dev.clone());
                        }
                        None => warn!(
                            "no connected interceptor of kind 0x{kind:02X} to observe {target:?}; skipping."
                        ),
                    },
                    None => warn!("cannot resolve observe target {target:?}; skipping."),
                }
            }
            for attack in &scenario.attacks {
                // Resolve a `when` reference into a live-traffic gate. A gated attack acts only while both its time window is open and the gate condition holds.
                let gate = match &attack.when {
                    Some(name) => match trigger_conds.get(name.as_str()) {
                        Some(Some(cond)) => match resolve_gate(cond) {
                            Ok(g) => Some(g),
                            Err(e) => {
                                warn!(
                                    "attack {:?}: cannot gate on `{name}`: {e}; skipping.",
                                    attack.target
                                );
                                continue;
                            }
                        },
                        Some(None) => {
                            warn!(
                                "attack {:?}: trigger `{name}` has no condition; skipping.",
                                attack.target
                            );
                            continue;
                        }
                        None => {
                            warn!(
                                "attack {:?}: unknown trigger `{name}`; skipping.",
                                attack.target
                            );
                            continue;
                        }
                    },
                    None => None,
                };
                // Parse the per-attack window; a present-but-unparseable value is a scenario bug worth surfacing rather than silently ignoring.
                let start = match attack.start.as_deref() {
                    Some(s) => match parse_duration(s) {
                        Some(d) => Some(d),
                        None => {
                            warn!(
                                "attack {:?} has an invalid `start` {s:?}; skipping.",
                                attack.target
                            );
                            continue;
                        }
                    },
                    None => None,
                };
                let hold = match attack.hold.as_deref() {
                    Some(s) => match parse_duration(s) {
                        Some(d) => Some(d),
                        None => {
                            warn!(
                                "attack {:?} has an invalid `for` {s:?}; skipping.",
                                attack.target
                            );
                            continue;
                        }
                    },
                    None => None,
                };
                let (w_start, w_end) = match attack_window(start, hold, duration) {
                    Some(w) => w,
                    None => {
                        warn!(
                            "attack {:?} window is empty (starts at/after the {:?} run); skipping.",
                            attack.target, duration
                        );
                        continue;
                    }
                };
                match resolve_attack(attack) {
                    Ok((kind, desc)) => match kind_map.get(&kind) {
                        Some(dev) => {
                            // A gate's source interface must keep emitting telemetry so the condition can be evaluated.
                            // Ensure it is read (observe filters out any device that is itself attacked).
                            if let Some(g) = &gate
                                && let Some(src) = kind_map.get(&g.kind)
                            {
                                observe_set.insert(src.clone());
                            }
                            sessions.entry(dev.clone()).or_default().push(WindowedDesc {
                                start: w_start,
                                end: w_end,
                                desc,
                                gate,
                            });
                        }
                        None => warn!(
                            "no connected interceptor of kind 0x{kind:02X} for target {:?}; skipping.",
                            attack.target
                        ),
                    },
                    Err(e) => warn!("skipping attack {:?}: {e}", attack.target),
                }
            }
        }

        // Devices to run in decode-passthrough for logging only.
        // A device that is also an attack target is driven by its attack session instead (an interceptor cannot be observed and attacked at the same time).
        let observe_devices: Vec<PathBuf> = observe_set
            .into_iter()
            .filter(|d| {
                if sessions.contains_key(d) {
                    warn!(
                        "device {} is both an attack and an observe target; attacking it \
                         (an interceptor cannot be observed and attacked at once).",
                        d.display()
                    );
                    false
                } else {
                    true
                }
            })
            .collect();

        if sessions.is_empty() && observe_devices.is_empty() {
            warn!("no dispatchable attacks or observers in scenario; nothing to do.");
            return Ok(());
        }

        let total: usize = sessions.values().map(Vec::len).sum();
        let targeted: Vec<PathBuf> = sessions.keys().cloned().collect();

        // Ingest received/tampered telemetry into the store across BOTH the warmup (decode) and attack phases.
        // If the store is unavailable, everything still runs (telemetry events are simply dropped).
        let (tx, rx) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        let store_cancel = cancel.child_token();
        let store_task = match Self::build_store() {
            Ok(store) => {
                let sc = store_cancel.clone();
                Some(tokio::spawn(async move { store.start(rx, sc).await }))
            }
            Err(e) => {
                drop(rx); // no receiver: senders get Err and events are dropped
                warn!("time-series store unavailable ({e}); running without telemetry ingestion");
                None
            }
        };

        // Track live golden signal values across the whole run so `when`-gated attacks can be evaluated against live traffic.
        // Subscribes to the same telemetry stream the store consumes.
        let signals = SignalStore::new();
        let tracker_cancel = cancel.child_token();
        let tracker_task = tokio::spawn(run_signal_tracker(
            tx.subscribe(),
            signals.clone(),
            tracker_cancel.clone(),
        ));

        // Observe-only interceptors run in decode-passthrough for the WHOLE run (warmup + attack), logging `received` telemetry transparently.
        // No wire perturbation, unlike a no-op `bias 0` (which is store-and-forward).
        let observe_cancel = cancel.child_token();
        let observe_task = if observe_devices.is_empty() {
            None
        } else {
            info!(
                "observing {} interceptor(s) in decode-passthrough for the run.",
                observe_devices.len()
            );
            Some(tokio::spawn(run_readers(
                observe_devices,
                tx.clone(),
                observe_cancel.clone(),
            )))
        };

        // Warmup phase: targeted interceptors run in decode mode, collecting a pristine `received` baseline.
        // `tampered` only starts once the attack does.
        if let Some(w) = warmup {
            if !cancel.is_cancelled() {
                info!(
                    "warmup {:?}: collecting baseline (decode) on {} interceptor(s) before attack.",
                    w,
                    targeted.len()
                );
                let phase = cancel.child_token();
                let readers =
                    tokio::spawn(run_readers(targeted.clone(), tx.clone(), phase.clone()));
                tokio::select! {
                    _ = cancel.cancelled() => {}
                    _ = tokio::time::sleep(w) => info!("warmup complete; starting attack."),
                }
                phase.cancel();
                let _ = readers.await;
            }
        }

        // Attack phase.
        if !cancel.is_cancelled() {
            info!(
                "dispatching {total} attack primitive(s) across {} interceptor(s) for {:?}.",
                sessions.len(),
                duration
            );
            let session_cancel = cancel.child_token();
            let handle = tokio::spawn(run_attack_sessions(
                sessions,
                signals.clone(),
                tx.clone(),
                session_cancel.clone(),
            ));

            tokio::select! {
                _ = cancel.cancelled() => info!("attack cancelled; reverting interceptors."),
                _ = tokio::time::sleep(duration) => info!("attack duration elapsed; reverting interceptors."),
            }
            session_cancel.cancel();
            let _ = handle.await;
        }

        // Stop the observe readers (they revert their interceptors to passthrough).
        observe_cancel.cancel();
        if let Some(t) = observe_task {
            let _ = t.await;
        }

        // Stop the signal tracker.
        tracker_cancel.cancel();
        let _ = tracker_task.await;

        // Stop the store after both phases.
        store_cancel.cancel();
        if let Some(store_task) = store_task {
            match store_task.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => warn!("store task error: {e}"),
                Err(e) => warn!("store task join error: {e}"),
            }
        }
        Ok(())
    }

    pub async fn start_headless(self, cancel: CancellationToken) -> Result<(), OrchestratorError> {
        trace!("Starting up orchestrator.");

        if cancel.is_cancelled() {
            trace!("Cancellation requested before startup; aborting.");
            return Ok(());
        }

        match self.mode {
            Mode::DecodePassthrough => {
                self.run_decode_passthrough(cancel).await?;
            }
            Mode::Attack => {
                let scenario_path: PathBuf = self
                    .scenario_path
                    .clone()
                    .ok_or(OrchestratorError::ScenarioPath)?;
                let src = tokio::fs::read_to_string(&scenario_path)
                    .await
                    .map_err(|source| OrchestratorError::ReadScenario {
                        path: scenario_path.clone(),
                        source,
                    })?;

                let scenarios = parse_file(&src)?;
                debug!(count = scenarios.len(), "parsed scenarios");
                self.run_attack(&scenarios, cancel).await?;
            }
        }

        Ok(())
    }
}

/// Splits a DSL quantity string like "100ms" or "0.5" into (value, unit).
fn split_quantity(s: &str) -> Option<(f64, String)> {
    let s = s.trim();
    let split = s
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || *c == '.'))
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let value: f64 = num.parse().ok()?;
    Some((value, unit.to_string()))
}

/// Parses a DSL duration/time string (e.g., "60s", "250ms") into a [`Duration`].
fn parse_duration(s: &str) -> Option<Duration> {
    let (v, unit) = split_quantity(s)?;
    let secs = match unit.as_str() {
        "ns" => v / 1e9,
        "us" | "µs" => v / 1e6,
        "ms" => v / 1e3,
        "" | "s" => v,
        "min" => v * 60.0,
        "h" => v * 3600.0,
        _ => return None,
    };
    Some(Duration::from_secs_f64(secs))
}

/// Computes an attack's `[start, end)` window within the attack phase from its optional `start`/`for` durations and the scenario `duration`.
/// `start` defaults to 0 (begins with the attack phase).
/// `for` defaults to the remainder (runs to the end).
/// Returns `None` if the window is empty or starts past the run, so the caller can skip a block that would never fire.
fn attack_window(
    start: Option<Duration>,
    hold: Option<Duration>,
    duration: Duration,
) -> Option<(Duration, Duration)> {
    let start = start.unwrap_or(Duration::ZERO);
    if start >= duration {
        return None;
    }
    let end = hold.map_or(duration, |h| (start + h).min(duration));
    if end <= start {
        return None;
    }
    Some((start, end))
}

/// Maps a UBX NAV-PVT field name to its index (matching `UBX_FIELD_OFF` in the firmware: 0=lon, 1=lat, 2=height, 3=ground speed).
fn ubx_field_index(name: &str) -> Option<u8> {
    Some(match name {
        "lon" | "longitude" => 0,
        "lat" | "latitude" => 1,
        "height" | "alt" | "altitude" => 2,
        "gspeed" | "ground_speed" | "speed" => 3,
        _ => return None,
    })
}

/// Maps a CRSF channel name to its index (AETR + AUX1..12, or `chN`).
fn crsf_channel_index(name: &str) -> Option<u8> {
    Some(match name {
        "roll" => 0,
        "pitch" => 1,
        "throttle" => 2,
        "yaw" => 3,
        n if n.starts_with("aux") => {
            let i: u8 = n.trim_start_matches("aux").parse().ok()?;
            if (1..=12).contains(&i) {
                3 + i
            } else {
                return None;
            }
        }
        n if n.starts_with("ch") => {
            let i: u8 = n.trim_start_matches("ch").parse().ok()?;
            if i < 16 { i } else { return None }
        }
        _ => return None,
    })
}

/// Hysteresis band as a fraction of the threshold magnitude (min 1), so a gated attack does not chatter on/off while the signal hovers at the threshold.
/// This constant sets how wide that on/off gap (the hysteresis band) is.
/// Example: a gate throttle > 1450. band = 1450 × 0.03 ≈ 43.5, so it switches on above 1450 and only switches back off once throttle drops below ~1406. A signal wobbling right around 1450 therefore doesn't flicker the attack on and off.
const GATE_HYSTERESIS_FRAC: f64 = 0.03;

/// Resolves a trigger's [`Condition`] into a runtime [`Gate`]: the signal's (kind, field) via [`resolve_target`], the numeric threshold, and a hysteresis release bound on the appropriate side of the comparator.
fn resolve_gate(cond: &Condition) -> Result<Gate, String> {
    let (kind, _port, field) = resolve_target(&cond.signal)?;
    if field == ATK_FIELD_DEFAULT {
        return Err(format!(
            "condition signal `{}` must name a specific channel/field",
            cond.signal
        ));
    }
    let threshold = match &cond.value {
        Value::Quantity(q) => split_quantity(q)
            .map(|(v, _)| v)
            .ok_or_else(|| format!("bad condition value `{q}`"))?,
        Value::Bool(_) => return Err("boolean conditions are not supported for gating".to_owned()),
    };
    let cmp = match cond.comparator {
        Comparator::Gt => GateCmp::Gt,
        Comparator::Lt => GateCmp::Lt,
        Comparator::Ge => GateCmp::Ge,
        Comparator::Le => GateCmp::Le,
        Comparator::Eq => GateCmp::Eq,
        Comparator::Ne => GateCmp::Ne,
    };
    let band = (threshold.abs() * GATE_HYSTERESIS_FRAC).max(1.0);
    let release = match cmp {
        GateCmp::Gt | GateCmp::Ge => threshold - band,
        GateCmp::Lt | GateCmp::Le => threshold + band,
        GateCmp::Eq | GateCmp::Ne => threshold,
    };
    Ok(Gate {
        kind,
        field,
        cmp,
        threshold,
        release,
    })
}

/// Resolves an `observe` target to just the interceptor kind. Decode-passthrough reports every port/field of that interceptor, so only the path head matters (`observe dshot`, `observe dshot.fc_to_esc1`, and `observe gps` are equivalent to their interceptor).
/// Returns `None` for an unknown interface.
fn observe_target_kind(target: &str) -> Option<u8> {
    match target.split('.').next().unwrap_or(target) {
        "crsf" => Some(frame_type::CRSF),
        "dshot" | "pwm" => Some(frame_type::DSHOT),
        "ubx" | "gps" => Some(frame_type::UBX),
        "vtx" | "tramp" => Some(frame_type::IRC_TRAMP),
        _ => None,
    }
}

/// Resolves a DSL `target` path (e.g. `crsf.rx_to_fc.throttle`) to the interceptor kind byte, the interceptor-specific port, and the field index.
fn resolve_target(target: &str) -> Result<(u8, u8, u8), String> {
    let segs: Vec<&str> = target.split('.').collect();
    let head = segs.first().copied().unwrap_or("");
    let (kind, port) = match head {
        "crsf" => {
            let port = match segs.get(1).copied() {
                Some("rx_to_fc") => 0,
                Some("fc_to_rx") => 1,
                other => return Err(format!("unknown crsf port {other:?}")),
            };
            (frame_type::CRSF, port)
        }
        "dshot" | "pwm" => {
            let port = match segs.get(1).copied() {
                Some(p) if p.starts_with("fc_to_esc") => {
                    let n: u8 = p
                        .trim_start_matches("fc_to_esc")
                        .parse()
                        .map_err(|_| format!("bad esc index in `{p}`"))?;
                    if !(1..=4).contains(&n) {
                        return Err(format!("esc index out of range (1..4): {n}"));
                    }
                    n - 1
                }
                other => return Err(format!("unknown dshot port {other:?}")),
            };
            (frame_type::DSHOT, port)
        }
        "ubx" | "gps" => {
            let port = match segs.get(1).copied() {
                Some("gps_to_fc") | None => 0,
                other => return Err(format!("unknown ubx port {other:?}")),
            };
            (frame_type::UBX, port)
        }
        "vtx" | "tramp" => {
            let port = match segs.get(1).copied() {
                Some("fc_to_vtx") | None => 0,
                other => return Err(format!("unknown vtx port {other:?}")),
            };
            (frame_type::IRC_TRAMP, port)
        }
        _ => return Err(format!("unknown target interceptor `{head}`")),
    };

    // CRSF and UBX expose named fields via the 3rd path segment.
    // Other interceptors act on the whole frame / their single natural field.
    let field = match segs.get(2).copied() {
        None => ATK_FIELD_DEFAULT,
        Some(name) if kind == frame_type::CRSF => {
            crsf_channel_index(name).ok_or_else(|| format!("unknown crsf channel `{name}`"))?
        }
        Some(name) if kind == frame_type::UBX => {
            ubx_field_index(name).ok_or_else(|| format!("unknown ubx field `{name}`"))?
        }
        Some(name) => return Err(format!("target `{head}` does not support a field `{name}`")),
    };

    Ok((kind, port, field))
}

/// Which primitives each interceptor kind actually implements in firmware.
/// A `(target, primitive)` pair outside this table would be accepted by the firmware's control frame but hit its `default:` branch and forward the frame unmodified (a silent no-op attack) so the resolver rejects it up front.
/// Keep in sync with the per-interceptor `switch (primitive)` handlers.
fn primitive_supported(kind: u8, prim: u8) -> bool {
    use primitive::*;
    match kind {
        // CRSF store-and-forward implements the full set.
        frame_type::CRSF => matches!(prim, DROP | SCALE | BIAS | DELAY | REPLAY),
        // DShot: everything except replay (delay is a whole-stream pipeline shift).
        frame_type::DSHOT => matches!(prim, DROP | SCALE | BIAS | DELAY),
        // UBX and Tramp store-and-forward: everything except replay.
        frame_type::UBX | frame_type::IRC_TRAMP => matches!(prim, DROP | SCALE | BIAS | DELAY),
        _ => false,
    }
}

/// Upper bound on an injected delay.
/// The firmware delay queue is bounded (CRSF 64 / UBX 16 frames).
/// Past a few seconds it overflows and forwards early, so a larger value would not be honoured faithfully.
/// Also keeps `delay_us` in `u32`.
const MAX_DELAY_US: f64 = 5_000_000.0;
/// DShot is a continuous high-rate stream, so its delay queue holds a bounded number of frames (`DSHOT_DELAY_QN`).
/// Cap the delay to what that queue can hold at a plausible update rate so the pipeline shift is honoured, not clamped.
const MAX_DSHOT_DELAY_US: f64 = 250_000.0;
/// Upper bound on a scale factor.
const MAX_SCALE: f64 = 1000.0;

/// Converts a parsed [`Attack`] into an interceptor kind + [`AttackDesc`].
fn resolve_attack(a: &Attack) -> Result<(u8, AttackDesc), String> {
    let target = a.target.as_deref().ok_or("attack has no `target`")?;
    let (kind, port, field) = resolve_target(target)?;

    let prim_str = a.primitive.as_deref().ok_or("attack has no `primitive`")?;
    let prim = match prim_str {
        "drop" => primitive::DROP,
        "scale" => primitive::SCALE,
        "bias" => primitive::BIAS,
        "delay" => primitive::DELAY,
        "replay" => primitive::REPLAY,
        other => return Err(format!("unknown primitive `{other}`")),
    };

    // Cross-field safeguard the grammar cannot express:
    // The firmware for this interceptor must actually implement this primitive, else the attack would be a silent no-op.
    if !primitive_supported(kind, prim) {
        return Err(format!(
            "primitive `{prim_str}` is not implemented for target `{target}`"
        ));
    }

    let mut desc = AttackDesc {
        port,
        primitive: prim,
        field,
        selector_kind: selector::ALL_FRAMES,
        selector_n: 0,
        count: a.count.unwrap_or(0) as u32,
        factor: 1.0,
        bias: 0,
        delay_us: 0,
    };

    // `apply_to`: `all_frames` (default) or `every N frames`.
    if let Some(sel) = a.apply_to.as_deref() {
        let sel = sel.trim();
        if sel.starts_with("every") {
            let n: u32 = sel
                .split_whitespace()
                .nth(1)
                .and_then(|x| x.parse().ok())
                .ok_or_else(|| format!("bad selector `{sel}`"))?;
            if n == 0 {
                return Err("`every N frames` requires N >= 1".to_owned());
            }
            desc.selector_kind = selector::EVERY_N;
            desc.selector_n = n;
        }
    }

    // Primitive-specific magnitude, with range validation.
    match prim {
        primitive::DELAY => {
            let m = a
                .magnitude
                .as_deref()
                .ok_or("`delay` requires a magnitude (e.g. 100ms)")?;
            let (v, unit) = split_quantity(m).ok_or_else(|| format!("bad magnitude `{m}`"))?;
            let us = match unit.as_str() {
                "ns" => v / 1e3,
                "" | "us" | "µs" => v,
                "ms" => v * 1e3,
                "s" => v * 1e6,
                _ => return Err(format!("bad delay unit `{unit}`")),
            };
            if !us.is_finite() || us < 1.0 {
                return Err(format!("`delay` magnitude must be positive: `{m}`"));
            }
            if us > MAX_DELAY_US {
                return Err(format!(
                    "`delay` magnitude `{m}` exceeds the {:.0} ms maximum",
                    MAX_DELAY_US / 1e3
                ));
            }
            if kind == frame_type::DSHOT {
                if us > MAX_DSHOT_DELAY_US {
                    return Err(format!(
                        "DShot `delay` magnitude `{m}` exceeds the {:.0} ms maximum \
                         (bounded by the per-motor queue depth)",
                        MAX_DSHOT_DELAY_US / 1e3
                    ));
                }
                // DShot delay is a whole-stream shift; a per-frame selector would only interleave stale frames among fresh ones (near no-op), so force `all_frames`.
                if desc.selector_kind == selector::EVERY_N {
                    warn!(
                        "DShot `delay` applies to the whole stream; ignoring `every N frames` \
                         and applying to all frames"
                    );
                    desc.selector_kind = selector::ALL_FRAMES;
                    desc.selector_n = 0;
                }
            }
            desc.delay_us = us as u32;
        }
        primitive::SCALE => {
            let m = a
                .magnitude
                .as_deref()
                .ok_or("`scale` requires a magnitude factor (e.g. 0.5)")?;
            let (v, _unit) = split_quantity(m).ok_or_else(|| format!("bad magnitude `{m}`"))?;
            if !v.is_finite() || v < 0.0 {
                return Err(format!("`scale` factor must be finite and >= 0: `{m}`"));
            }
            if v > MAX_SCALE {
                return Err(format!(
                    "`scale` factor `{m}` exceeds the {MAX_SCALE} maximum"
                ));
            }
            desc.factor = v as f32;
        }
        primitive::BIAS => {
            let m = a
                .magnitude
                .as_deref()
                .ok_or("`bias` requires a magnitude offset")?;
            let (v, _unit) = split_quantity(m).ok_or_else(|| format!("bad magnitude `{m}`"))?;
            if !v.is_finite() || v < i32::MIN as f64 || v > i32::MAX as f64 {
                return Err(format!("`bias` offset `{m}` out of range"));
            }
            desc.bias = v as i32;
        }
        _ => {}
    }

    // Soft warnings for parameters the chosen primitive silently ignores.
    if a.count.is_some() && prim != primitive::DROP {
        warn!("`count` is ignored for primitive `{prim_str}` (only `drop` consumes it)");
    }
    if a.magnitude.is_some() && matches!(prim, primitive::DROP | primitive::REPLAY) {
        warn!("`magnitude` is ignored for primitive `{prim_str}`");
    }

    Ok((kind, desc))
}

/// Parses an entire scenario file into a list of validated [`Scenario`]s.
fn parse_file(src: &str) -> Result<Vec<Scenario>, OrchestratorError> {
    let mut scenarios = Vec::new();
    // `parse(Rule::file, ..)` yields a single `file` pair on success.
    for file in ScenarioParser::parse(Rule::file, src).map_err(Box::new)? {
        for pair in file.into_inner() {
            if pair.as_rule() == Rule::scenario {
                let scenario = parse_scenario(pair);
                validate_scenario(&scenario)?;
                scenarios.push(scenario);
            }
        }
    }
    Ok(scenarios)
}

fn parse_scenario(pair: Pair<Rule>) -> Scenario {
    let mut s = Scenario::default();
    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::identifier => s.name = inner.as_str().to_owned(),
            Rule::description => s.description = first_value(inner).map(|v| unquote(&v)),
            Rule::duration => s.duration = first_value(inner),
            Rule::warmup => s.warmup = first_value(inner),
            Rule::observe => {
                if let Some(t) = first_value(inner) {
                    s.observe.push(t);
                }
            }
            Rule::trigger => s.triggers.push(parse_trigger(inner)),
            Rule::attack => s.attacks.push(parse_attack(inner)),
            _ => {}
        }
    }
    s
}

fn parse_trigger(pair: Pair<Rule>) -> Trigger {
    let mut t = Trigger::default();
    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::identifier => t.name = inner.as_str().to_owned(),
            Rule::source => t.source = first_value(inner),
            Rule::when_clause => {
                t.condition = inner.into_inner().next().and_then(parse_condition);
            }
            _ => {}
        }
    }
    t
}

fn parse_attack(pair: Pair<Rule>) -> Attack {
    let mut a = Attack::default();
    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::target => a.target = first_value(inner),
            Rule::primitive => a.primitive = first_value(inner),
            Rule::apply_to => a.apply_to = first_value(inner),
            Rule::when_ref => a.when = first_value(inner),
            Rule::count => a.count = first_value(inner).and_then(|s| s.parse().ok()),
            Rule::atk_start => a.start = first_value(inner),
            Rule::atk_for => a.hold = first_value(inner),
            // `magnitude` wraps a single `quantity`, e.g. `100ms`, `0.5`, `200`.
            Rule::magnitude => {
                a.magnitude = inner.into_inner().next().map(|v| v.as_str().to_owned())
            }
            _ => {}
        }
    }
    a
}

fn parse_condition(pair: Pair<Rule>) -> Option<Condition> {
    // condition = { path ~ comparator ~ value }
    let mut it = pair.into_inner();
    let signal = it.next()?.as_str().to_owned();
    let comparator = it.next()?.as_str().parse::<Comparator>().ok()?;
    let value = parse_value(it.next()?);
    Some(Condition {
        signal,
        comparator,
        value,
    })
}

fn parse_value(pair: Pair<Rule>) -> Value {
    // value = { boolean | quantity }
    match pair.into_inner().next() {
        Some(p) if p.as_rule() == Rule::boolean => Value::Bool(p.as_str() == "true"),
        Some(p) => Value::Quantity(p.as_str().to_owned()),
        None => Value::Quantity(String::new()),
    }
}

/// Semantic checks that the grammar cannot express on its own.
fn validate_scenario(s: &Scenario) -> Result<(), OrchestratorError> {
    let known: HashSet<&str> = s.triggers.iter().map(|t| t.name.as_str()).collect();

    let err = |message: String| OrchestratorError::Validation {
        scenario: s.name.clone(),
        message,
    };

    for attack in &s.attacks {
        // A `when` reference must resolve to a defined trigger.
        if let Some(name) = &attack.when {
            if !known.contains(name.as_str()) {
                return Err(err(format!("attack references unknown trigger `{name}`")));
            }
        }
    }
    Ok(())
}

/// Returns the string of a rule's single inner value token, if present.
fn first_value(pair: Pair<Rule>) -> Option<String> {
    pair.into_inner().next().map(|p| p.as_str().to_owned())
}

/// Strips one matched pair of surrounding double quotes, leaving inner content intact.
fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(s)
        .to_owned()
}

#[cfg(test)]
mod attack_tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("60s"), Some(Duration::from_secs(60)));
        assert_eq!(parse_duration("100ms"), Some(Duration::from_millis(100)));
        assert_eq!(parse_duration("2min"), Some(Duration::from_secs(120)));
        assert_eq!(parse_duration("bogus"), None);
    }

    #[test]
    fn targets() {
        assert_eq!(
            resolve_target("crsf.rx_to_fc.throttle"),
            Ok((frame_type::CRSF, 0, 2))
        );
        assert_eq!(
            resolve_target("dshot.fc_to_esc1"),
            Ok((frame_type::DSHOT, 0, ATK_FIELD_DEFAULT))
        );
        assert_eq!(
            resolve_target("dshot.fc_to_esc4"),
            Ok((frame_type::DSHOT, 3, ATK_FIELD_DEFAULT))
        );
        assert!(resolve_target("dshot.fc_to_esc9").is_err());
        assert!(resolve_target("nope.x").is_err());
    }

    fn attack(target: &str, primitive: &str) -> Attack {
        Attack {
            target: Some(target.to_owned()),
            primitive: Some(primitive.to_owned()),
            ..Default::default()
        }
    }

    #[test]
    fn latency_scenario_attack() {
        let mut a = attack("crsf.rx_to_fc", "delay");
        a.magnitude = Some("100ms".to_owned());
        a.apply_to = Some("all_frames".to_owned());
        let (kind, desc) = resolve_attack(&a).unwrap();
        assert_eq!(kind, frame_type::CRSF);
        assert_eq!(desc.primitive, primitive::DELAY);
        assert_eq!(desc.port, 0);
        assert_eq!(desc.delay_us, 100_000);
        assert_eq!(desc.selector_kind, selector::ALL_FRAMES);
    }

    #[test]
    fn coordinated_dropout_attacks() {
        let mut drop = attack("crsf.rx_to_fc", "drop");
        drop.count = Some(20);
        let (kind, desc) = resolve_attack(&drop).unwrap();
        assert_eq!(kind, frame_type::CRSF);
        assert_eq!(desc.primitive, primitive::DROP);
        assert_eq!(desc.count, 20);

        let mut scale = attack("dshot.fc_to_esc1", "scale");
        scale.magnitude = Some("0.5".to_owned());
        let (kind, desc) = resolve_attack(&scale).unwrap();
        assert_eq!(kind, frame_type::DSHOT);
        assert_eq!(desc.primitive, primitive::SCALE);
        assert_eq!(desc.port, 0);
        assert_eq!(desc.factor, 0.5);
    }

    #[test]
    fn warmup_parsed() {
        let src = r#"
            scenario s {
                description "x"
                duration 60s
                warmup 5s
                attack {
                    target crsf.rx_to_fc
                    primitive delay
                    magnitude 100ms
                    apply_to all_frames
                }
            }
        "#;
        let scenarios = parse_file(src).unwrap();
        assert_eq!(scenarios.len(), 1);
        assert_eq!(scenarios[0].warmup.as_deref(), Some("5s"));
        assert_eq!(
            scenarios[0].warmup.as_deref().and_then(parse_duration),
            Some(Duration::from_secs(5))
        );
    }

    #[test]
    fn ubx_field_bias() {
        assert_eq!(
            resolve_target("ubx.gps_to_fc.lat"),
            Ok((frame_type::UBX, 0, 1))
        );
        assert_eq!(
            resolve_target("ubx.gps_to_fc.height"),
            Ok((frame_type::UBX, 0, 2))
        );
        assert!(resolve_target("ubx.gps_to_fc.speedo").is_err());

        let mut a = attack("ubx.gps_to_fc.lat", "bias");
        a.magnitude = Some("100000".to_owned());
        let (kind, desc) = resolve_attack(&a).unwrap();
        assert_eq!(kind, frame_type::UBX);
        assert_eq!(desc.primitive, primitive::BIAS);
        assert_eq!(desc.field, 1); // latitude
        assert_eq!(desc.bias, 100_000); // +0.01 deg in 1e-7 units
    }

    #[test]
    fn every_n_selector_and_bias() {
        let mut a = attack("crsf.rx_to_fc.yaw", "bias");
        a.magnitude = Some("50".to_owned());
        a.apply_to = Some("every 5 frames".to_owned());
        let (_kind, desc) = resolve_attack(&a).unwrap();
        assert_eq!(desc.field, 3); // yaw
        assert_eq!(desc.bias, 50);
        assert_eq!(desc.selector_kind, selector::EVERY_N);
        assert_eq!(desc.selector_n, 5);
    }

    #[test]
    fn rejects_primitive_unsupported_on_target() {
        // Only CRSF implements replay; the others must reject it.
        assert!(resolve_attack(&attack("dshot.fc_to_esc1", "replay")).is_err());
        assert!(resolve_attack(&attack("ubx.gps_to_fc", "replay")).is_err());
        assert!(resolve_attack(&attack("vtx.fc_to_vtx", "replay")).is_err());
        // ...and CRSF replay resolves fine (no magnitude required).
        assert!(resolve_attack(&attack("crsf.rx_to_fc", "replay")).is_ok());
    }

    #[test]
    fn dshot_delay_supported_and_capped() {
        // DShot delay is a whole-stream pipeline shift.
        let mut d = attack("dshot.fc_to_esc1", "delay");
        d.magnitude = Some("100ms".to_owned());
        let (kind, desc) = resolve_attack(&d).unwrap();
        assert_eq!(kind, frame_type::DSHOT);
        assert_eq!(desc.primitive, primitive::DELAY);
        assert_eq!(desc.delay_us, 100_000);

        // Beyond the queue-bounded DShot cap (250 ms) it is rejected, even though it is within the generic 5 s maximum.
        let mut too_long = attack("dshot.fc_to_esc1", "delay");
        too_long.magnitude = Some("400ms".to_owned());
        assert!(resolve_attack(&too_long).is_err());
        // The same 400 ms is fine on CRSF (larger queue-bounded budget).
        let mut crsf_ok = attack("crsf.rx_to_fc", "delay");
        crsf_ok.magnitude = Some("400ms".to_owned());
        assert!(resolve_attack(&crsf_ok).is_ok());

        // A per-frame selector on a DShot delay is forced back to all_frames.
        let mut every = attack("dshot.fc_to_esc2", "delay");
        every.magnitude = Some("50ms".to_owned());
        every.apply_to = Some("every 4 frames".to_owned());
        let (_k, desc) = resolve_attack(&every).unwrap();
        assert_eq!(desc.selector_kind, selector::ALL_FRAMES);
        assert_eq!(desc.selector_n, 0);
    }

    #[test]
    fn rejects_out_of_range_magnitudes() {
        let bad_delay = |m: &str| {
            let mut a = attack("crsf.rx_to_fc", "delay");
            a.magnitude = Some(m.to_owned());
            resolve_attack(&a)
        };
        assert!(bad_delay("0ms").is_err()); // zero delay is a no-op
        assert!(bad_delay("10s").is_err()); // beyond the queue-bounded maximum
        assert!(bad_delay("100ms").is_ok());

        let mut big_scale = attack("dshot.fc_to_esc1", "scale");
        big_scale.magnitude = Some("2000".to_owned());
        assert!(resolve_attack(&big_scale).is_err());

        let mut huge_bias = attack("ubx.gps_to_fc.lat", "bias");
        huge_bias.magnitude = Some("99999999999".to_owned()); // > i32::MAX
        assert!(resolve_attack(&huge_bias).is_err());
    }

    /// Every scenario shipped under `attack-scenarios/` must parse and every one of its attacks must resolve to a valid descriptor.
    /// Guards the DSL examples against grammar/resolver drift (e.g. an invalid `target`).
    #[test]
    fn shipped_scenarios_parse_and_resolve() {
        fn uavx_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir)
                .expect("read attack-scenarios dir")
                .flatten()
            {
                let path = entry.path();
                if path.is_dir() {
                    uavx_files(&path, out);
                } else if path.extension().is_some_and(|e| e == "uavx") {
                    out.push(path);
                }
            }
        }

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../attack-scenarios");
        let mut files = Vec::new();
        uavx_files(&root, &mut files);
        assert!(!files.is_empty(), "no scenario files found under {root:?}");

        for file in files {
            let src = std::fs::read_to_string(&file).unwrap();
            let scenarios =
                parse_file(&src).unwrap_or_else(|e| panic!("parse failed for {file:?}: {e}"));
            for s in &scenarios {
                for a in &s.attacks {
                    resolve_attack(a)
                        .unwrap_or_else(|e| panic!("resolve failed for {file:?}: {e}"));
                }
            }
        }
    }

    #[test]
    fn attack_windows() {
        let d = Duration::from_secs(60);
        let s = Duration::from_secs;
        // Defaults: whole run.
        assert_eq!(attack_window(None, None, d), Some((s(0), s(60))));
        // Start only: runs from the offset to the end.
        assert_eq!(attack_window(Some(s(15)), None, d), Some((s(15), s(60))));
        // Start + for: a bounded window (the sequential example's phases).
        assert_eq!(
            attack_window(Some(s(0)), Some(s(20)), d),
            Some((s(0), s(20)))
        );
        assert_eq!(
            attack_window(Some(s(20)), Some(s(20)), d),
            Some((s(20), s(40)))
        );
        // Overlap is expressible: 15..45 overlaps 0..20.
        assert_eq!(
            attack_window(Some(s(15)), Some(s(30)), d),
            Some((s(15), s(45)))
        );
        // `for` past the run is clamped to the duration.
        assert_eq!(
            attack_window(Some(s(50)), Some(s(30)), d),
            Some((s(50), s(60)))
        );
        // Empty / out-of-range windows are rejected.
        assert_eq!(attack_window(Some(s(60)), None, d), None);
        assert_eq!(attack_window(Some(s(70)), None, d), None);
        assert_eq!(attack_window(Some(s(10)), Some(s(0)), d), None);
    }

    #[test]
    fn parses_per_attack_window_fields() {
        let src = r#"
            scenario s {
                duration 60s
                attack {
                    target crsf.rx_to_fc
                    primitive drop
                    count 0
                    start 20s
                    for 15s
                }
            }
        "#;
        let scenarios = parse_file(src).unwrap();
        let a = &scenarios[0].attacks[0];
        assert_eq!(a.start.as_deref(), Some("20s"));
        assert_eq!(a.hold.as_deref(), Some("15s"));
    }

    #[test]
    fn gate_resolution() {
        let cond = Condition {
            signal: "crsf.rx_to_fc.throttle".to_owned(),
            comparator: Comparator::Gt,
            value: Value::Quantity("1450".to_owned()),
        };
        let g = resolve_gate(&cond).unwrap();
        assert_eq!(g.kind, frame_type::CRSF);
        assert_eq!(g.field, 2); // throttle
        assert_eq!(g.threshold, 1450.0);
        assert!(matches!(g.cmp, GateCmp::Gt));
        assert!(g.release < g.threshold, "`>` releases below the threshold");

        // A condition must name a specific channel/field.
        let no_field = Condition {
            signal: "crsf.rx_to_fc".to_owned(),
            comparator: Comparator::Gt,
            value: Value::Quantity("1000".to_owned()),
        };
        assert!(resolve_gate(&no_field).is_err());

        // Boolean conditions are not gateable.
        let boolean = Condition {
            signal: "crsf.rx_to_fc.throttle".to_owned(),
            comparator: Comparator::Eq,
            value: Value::Bool(true),
        };
        assert!(resolve_gate(&boolean).is_err());
    }

    #[test]
    fn observe_kind_resolution() {
        assert_eq!(observe_target_kind("dshot"), Some(frame_type::DSHOT));
        assert_eq!(
            observe_target_kind("dshot.fc_to_esc1"),
            Some(frame_type::DSHOT)
        );
        assert_eq!(observe_target_kind("crsf.rx_to_fc"), Some(frame_type::CRSF));
        assert_eq!(observe_target_kind("gps"), Some(frame_type::UBX));
        assert_eq!(
            observe_target_kind("vtx.fc_to_vtx"),
            Some(frame_type::IRC_TRAMP)
        );
        assert_eq!(observe_target_kind("nope"), None);
    }

    #[test]
    fn parses_observe() {
        let src = r#"
            scenario s {
                duration 60s
                observe dshot.fc_to_esc1
                observe crsf.rx_to_fc
                attack { target ubx.gps_to_fc.lat  primitive bias  magnitude 100 }
            }
        "#;
        let scenarios = parse_file(src).unwrap();
        assert_eq!(
            scenarios[0].observe,
            vec!["dshot.fc_to_esc1".to_owned(), "crsf.rx_to_fc".to_owned()]
        );
    }

    #[test]
    fn grammar_rejects_unknown_primitive() {
        // The closed `primitive_kind` rule now fails at parse time.
        let src = r#"
            scenario s {
                duration 1s
                attack {
                    target crsf.rx_to_fc
                    primitive teleport
                }
            }
        "#;
        assert!(parse_file(src).is_err());
    }
}
