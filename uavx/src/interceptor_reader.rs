//! Reads decoded telemetry frames from the interceptors over their USB-CDC serial links and republishes them as [`InterceptorEvent`]s on a broadcast channel for the persistence [`Store`](persistence::store::Store) to consume.
//! Each interceptor's frame carries a self-identifying type byte, so a device does not need to be mapped to a specific interceptor up front (one reader task per serial device is enough).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use persistence::frame::{
    AttackDesc, FrameDecoder, attack_frame, control_frame, ctrl_cmd, frame_type, parse_identity,
};
use persistence::{InterceptorEvent, Stage};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tokio::task::JoinSet;
use tokio_serial::{SerialPortBuilderExt, SerialStream};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

/// USB-CDC ignores the line rate, but tokio-serial still requires one.
const CDC_BAUD: u32 = 115_200;
/// Backoff before retrying a serial device that could not be opened or dropped.
const RETRY_DELAY: Duration = Duration::from_secs(1);
/// Read chunk size.
const READ_BUF: usize = 512;

/// Resend the active command well inside the firmware's keepalive timeout (2 s), so a stopped/crashed orchestrator makes interceptors revert to passthrough.
const KEEPALIVE_INTERVAL: Duration = Duration::from_millis(500);
/// How long to wait for an interceptor to answer an IDENTIFY handshake.
const IDENTIFY_TIMEOUT: Duration = Duration::from_millis(1500);

/// Resolves the device list: explicit `--device` args take precedence, otherwise the comma-separated `UAVX_DEVICES` environment variable is used.
pub fn resolve_devices(cli_devices: Vec<PathBuf>) -> Vec<PathBuf> {
    if !cli_devices.is_empty() {
        return cli_devices;
    }
    match std::env::var("UAVX_DEVICES") {
        Ok(list) => list
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Spawns one reader task per device and blocks until cancellation.
/// Individual device errors are logged and retried.
pub async fn run_readers(
    devices: Vec<PathBuf>,
    tx: broadcast::Sender<InterceptorEvent>,
    cancel: CancellationToken,
) {
    let mut tasks = JoinSet::new();
    for device in devices {
        let tx = tx.clone();
        let cancel = cancel.clone();
        tasks.spawn(async move { read_device_loop(device, tx, cancel).await });
    }

    while let Some(res) = tasks.join_next().await {
        if let Err(e) = res {
            error!("interceptor reader task panicked: {e}");
        }
    }
}

/// Opens a single device and reads frames from it, reconnecting on failure, until cancellation.
async fn read_device_loop(
    device: PathBuf,
    tx: broadcast::Sender<InterceptorEvent>,
    cancel: CancellationToken,
) {
    let name = device.display().to_string();
    loop {
        if cancel.is_cancelled() {
            return;
        }

        let port = match tokio_serial::new(&name, CDC_BAUD).open_native_async() {
            Ok(port) => port,
            Err(e) => {
                warn!("cannot open interceptor device {name}: {e}; retrying");
                if wait_or_cancel(&cancel, RETRY_DELAY).await {
                    return;
                }
                continue;
            }
        };

        info!("reading decoded interceptor telemetry from {name}");
        let keepalive = control_frame(ctrl_cmd::DECODE, &[]);
        if read_frames(port, &tx, &cancel, &keepalive).await {
            return; // cancelled
        }

        warn!("interceptor device {name} closed; reconnecting");
        if wait_or_cancel(&cancel, RETRY_DELAY).await {
            return;
        }
    }
}

/// Pumps bytes from an open port through the frame decoder, publishing telemetry events, while resending `keepalive_frame` on the keepalive interval to hold the interceptor in its mode.
/// Used for both decode (DECODE keepalive) and attack (ATTACK-config keepalive) (both emit received/tampered telemetry).
/// Returns `true` if it stopped because of cancellation, `false` on error/EOF.
async fn read_frames(
    mut port: SerialStream,
    tx: &broadcast::Sender<InterceptorEvent>,
    cancel: &CancellationToken,
    keepalive_frame: &[u8],
) -> bool {
    let mut decoder = FrameDecoder::new();
    let mut buf = [0u8; READ_BUF];

    // `interval`'s first tick fires immediately, sending the initial command.
    let mut keepalive = tokio::time::interval(KEEPALIVE_INTERVAL);

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                // Ask the interceptor to return to transparent passthrough now.
                let _ = port.write_all(&control_frame(ctrl_cmd::PASSTHROUGH, &[])).await;
                let _ = port.flush().await;
                return true;
            }
            _ = keepalive.tick() => {
                if let Err(e) = port.write_all(keepalive_frame).await {
                    error!("control write failed on interceptor device: {e}");
                    return false; // reconnect
                }
            }
            result = port.read(&mut buf) => {
                match result {
                    Ok(0) => return false, // EOF
                    Ok(n) => {
                        let now = Utc::now().timestamp_nanos_opt().unwrap_or_default();
                        for event in decoder.push(&buf[..n], now) {
                            debug!("decoded interceptor event: {event}");
                            // A lagging/absent Store must not stall the reader.
                            if tx.send(event).is_err() {
                                // No receivers yet; keep reading, events are dropped.
                            }
                        }
                    }
                    Err(e) => {
                        error!("read error on interceptor device: {e}");
                        return false;
                    }
                }
            }
        }
    }
}

/// Sleeps for `delay` unless cancelled first. Returns `true` if cancelled.
async fn wait_or_cancel(cancel: &CancellationToken, delay: Duration) -> bool {
    tokio::select! {
        _ = cancel.cancelled() => true,
        _ = tokio::time::sleep(delay) => false,
    }
}

/// Probes every device with an IDENTIFY handshake and returns a map from interceptor-kind byte (the `TELEM_TYPE_*` value) to its serial device.
pub async fn identify_devices(devices: &[PathBuf]) -> HashMap<u8, PathBuf> {
    let mut map = HashMap::new();
    for device in devices {
        let name = device.display().to_string();
        match identify_one(&name).await {
            Some(kind) => {
                info!("identified interceptor kind 0x{kind:02X} on {name}");
                if let Some(prev) = map.insert(kind, device.clone()) {
                    warn!(
                        "two devices report kind 0x{kind:02X} ({} and {name}); using {name}",
                        prev.display()
                    );
                }
            }
            None => warn!("device {name} did not answer IDENTIFY; ignoring"),
        }
    }
    map
}

async fn identify_one(name: &str) -> Option<u8> {
    let mut port = tokio_serial::new(name, CDC_BAUD)
        .open_native_async()
        .map_err(|e| warn!("cannot open {name} to identify: {e}"))
        .ok()?;

    // The interceptor may already be streaming (nudge it to answer promptly).
    let _ = port
        .write_all(&control_frame(ctrl_cmd::IDENTIFY, &[]))
        .await;
    let _ = port.flush().await;

    let mut buf = vec![0u8; READ_BUF];
    let mut acc: Vec<u8> = Vec::new();
    let deadline = tokio::time::Instant::now() + IDENTIFY_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return None;
        }
        // Re-send periodically in case the first command was missed.
        let _ = port
            .write_all(&control_frame(ctrl_cmd::IDENTIFY, &[]))
            .await;
        match tokio::time::timeout(Duration::from_millis(250), port.read(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => {
                acc.extend_from_slice(&buf[..n]);
                if let Some(kind) = parse_identity(&acc) {
                    return Some(kind);
                }
                if acc.len() > 4096 {
                    acc.drain(0..acc.len() - 256); // bound the scan buffer
                }
            }
            Ok(Ok(_)) => return None, // EOF
            Ok(Err(_)) => return None,
            Err(_) => {} // read timed out; loop and retry within the deadline
        }
    }
}

/// Latest golden (`received`) signal values, keyed by (interceptor kind, field index), kept current from the live telemetry stream and read by the windowed dispatch to evaluate `when` gates.
/// Field indices match the DSL resolver (CRSF channel 0..15, UBX field 0..3).
#[derive(Clone, Default)]
pub struct SignalStore {
    inner: Arc<Mutex<HashMap<(u8, u8), i64>>>,
}

impl SignalStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, kind: u8, field: u8) -> Option<i64> {
        self.inner.lock().unwrap().get(&(kind, field)).copied()
    }

    /// Records the golden values carried by one event. Only `received` frames reflect the untouched signal, so tampered frames are ignored.
    fn update(&self, ev: &InterceptorEvent) {
        let mut m = self.inner.lock().unwrap();
        match *ev {
            InterceptorEvent::Crsf {
                stage: Stage::Received,
                channels,
                ..
            } => {
                for (i, c) in channels.iter().enumerate() {
                    m.insert((frame_type::CRSF, i as u8), *c as i64);
                }
            }
            InterceptorEvent::Ubx {
                stage: Stage::Received,
                longitude,
                latitude,
                height_mm,
                ground_speed_mm_s,
                ..
            } => {
                m.insert((frame_type::UBX, 0), longitude as i64);
                m.insert((frame_type::UBX, 1), latitude as i64);
                m.insert((frame_type::UBX, 2), height_mm as i64);
                m.insert((frame_type::UBX, 3), ground_speed_mm_s as i64);
            }
            InterceptorEvent::IrcTramp {
                stage: Stage::Received,
                frequency_mhz,
                power_mw,
                temperature_c,
                ..
            } => {
                m.insert((frame_type::IRC_TRAMP, 0), frequency_mhz as i64);
                m.insert((frame_type::IRC_TRAMP, 1), power_mw as i64);
                m.insert((frame_type::IRC_TRAMP, 2), temperature_c as i64);
            }
            _ => {}
        }
    }
}

/// Subscribes to the telemetry stream and keeps `store` current with the latest golden signal values, so gated attacks can be evaluated against live traffic.
pub async fn run_signal_tracker(
    mut rx: broadcast::Receiver<InterceptorEvent>,
    store: SignalStore,
    cancel: CancellationToken,
) {
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return,
            r = rx.recv() => match r {
                Ok(ev) => store.update(&ev),
                Err(broadcast::error::RecvError::Lagged(_)) => continue, // fine to miss some
                Err(broadcast::error::RecvError::Closed) => return,
            },
        }
    }
}

/// Comparison operator for a `when` gate.
#[derive(Clone, Copy, Debug)]
pub enum GateCmp {
    Gt,
    Lt,
    Ge,
    Le,
    Eq,
    Ne,
}

/// A live-traffic condition gating an attack:
/// the attack acts only while the signal at (kind, field) satisfies `cmp threshold`.
/// Once active, the gate holds until the signal passes `release` (so a value hovering at the threshold does not chatter the attack on and off).
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub kind: u8,
    pub field: u8,
    pub cmp: GateCmp,
    pub threshold: f64,
    pub release: f64,
}

impl Gate {
    /// Whether the gate holds for `value`, given whether it is currently latched active.
    fn holds(&self, value: f64, latched: bool) -> bool {
        let bound = if latched {
            self.release
        } else {
            self.threshold
        };
        match self.cmp {
            GateCmp::Gt => value > bound,
            GateCmp::Lt => value < bound,
            GateCmp::Ge => value >= bound,
            GateCmp::Le => value <= bound,
            GateCmp::Eq => (value - bound).abs() < f64::EPSILON,
            GateCmp::Ne => (value - bound).abs() >= f64::EPSILON,
        }
    }
}

/// One attack descriptor plus its scheduling window (offsets from the start of the attack phase) and an optional live-traffic `gate`.
/// The descriptor is active only while `start <= elapsed < end` AND the gate (if any) currently holds.
#[derive(Clone)]
pub struct WindowedDesc {
    pub start: Duration,
    pub end: Duration,
    pub desc: AttackDesc,
    pub gate: Option<Gate>,
}

/// How often the window-aware loop re-evaluates the active set.
/// Bounds how late a window boundary (start/end of a block) can take effect.
/// Well under the 500 ms keepalive so boundaries land promptly.
const WINDOW_TICK: Duration = Duration::from_millis(100);

/// Drives a set of attack sessions (one per device, each carrying every attack aimed at that interceptor together with its scheduling window).
/// Per device, the active descriptor set is recomputed against a shared phase clock, so blocks turn on/off at their `start`/`for` offsets.
/// The resulting ATTACK config (or PASSTHROUGH when nothing is active) is (re)sent as the keepalive.
/// Reads the interceptor's received/tampered telemetry onto `tx`, and on cancellation reverts to passthrough.
/// Returns when all sessions have stopped.
pub async fn run_attack_sessions(
    sessions: HashMap<PathBuf, Vec<WindowedDesc>>,
    store: SignalStore,
    tx: broadcast::Sender<InterceptorEvent>,
    cancel: CancellationToken,
) {
    // Shared t0 so every device's windows align to the same attack-phase start.
    let phase_start = Instant::now();
    let mut tasks = JoinSet::new();
    for (device, windows) in sessions {
        let tx = tx.clone();
        let cancel = cancel.clone();
        let store = store.clone();
        tasks.spawn(async move {
            attack_device_loop(device, windows, phase_start, store, tx, cancel).await
        });
    }
    while let Some(res) = tasks.join_next().await {
        if let Err(e) = res {
            error!("attack session task panicked: {e}");
        }
    }
}

async fn attack_device_loop(
    device: PathBuf,
    windows: Vec<WindowedDesc>,
    phase_start: Instant,
    store: SignalStore,
    tx: broadcast::Sender<InterceptorEvent>,
    cancel: CancellationToken,
) {
    let name = device.display().to_string();
    loop {
        if cancel.is_cancelled() {
            return;
        }
        let port = match tokio_serial::new(&name, CDC_BAUD).open_native_async() {
            Ok(p) => p,
            Err(e) => {
                warn!("cannot open interceptor device {name} for attack: {e}; retrying");
                if wait_or_cancel(&cancel, RETRY_DELAY).await {
                    return;
                }
                continue;
            }
        };
        info!(
            "attacking via {name}: {} scheduled primitive(s)",
            windows.len()
        );

        if attack_read_windowed(port, &windows, phase_start, &store, &tx, &cancel).await {
            return; // cancelled
        }
        warn!("interceptor device {name} closed during attack; reconnecting");
        if wait_or_cancel(&cancel, RETRY_DELAY).await {
            return;
        }
    }
}

/// The control frame for the current instant:
/// an ATTACK config with the descriptors whose time window is open AND whose gate (if any) currently holds, or a DECODE keepalive when none are active.
/// DECODE (not PASSTHROUGH) during gaps keeps the line transparent while still emitting telemetry (so a gate's source signal keeps flowing and observation is uninterrupted).
/// `latched` remembers, for each gated attack, whether it was on during the last check.
fn windowed_control_frame(
    windows: &[WindowedDesc],
    elapsed: Duration,
    store: &SignalStore,
    latched: &mut [bool],
) -> Vec<u8> {
    let mut active: Vec<AttackDesc> = Vec::new();
    for (i, w) in windows.iter().enumerate() {
        if !(w.start <= elapsed && elapsed < w.end) {
            latched[i] = false; // window closed: reset the hysteresis latch
            continue;
        }
        let holds = match &w.gate {
            None => true,
            Some(g) => match store.get(g.kind, g.field) {
                Some(v) => {
                    let h = g.holds(v as f64, latched[i]);
                    latched[i] = h;
                    h
                }
                // No signal seen yet — can't confirm the condition, so stay off.
                None => {
                    latched[i] = false;
                    false
                }
            },
        };
        if holds {
            active.push(w.desc);
        }
    }
    if active.is_empty() {
        control_frame(ctrl_cmd::DECODE, &[])
    } else {
        attack_frame(&active)
    }
}

/// Like [`read_frames`] but recomputes the control frame from the scheduling windows and live gates each tick:
/// it writes on every keepalive interval and immediately whenever the active set changes (a block starting/ending, or a gate opening/closing).
/// Returns `true` if it stopped because of cancellation, `false` on error/EOF.
async fn attack_read_windowed(
    mut port: SerialStream,
    windows: &[WindowedDesc],
    phase_start: Instant,
    store: &SignalStore,
    tx: &broadcast::Sender<InterceptorEvent>,
    cancel: &CancellationToken,
) -> bool {
    let mut decoder = FrameDecoder::new();
    let mut buf = [0u8; READ_BUF];
    let mut tick = tokio::time::interval(WINDOW_TICK);
    let mut last_frame: Option<Vec<u8>> = None;
    let mut last_send: Option<Instant> = None;
    let mut latched = vec![false; windows.len()];

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = port.write_all(&control_frame(ctrl_cmd::PASSTHROUGH, &[])).await;
                let _ = port.flush().await;
                return true;
            }
            _ = tick.tick() => {
                let frame = windowed_control_frame(windows, phase_start.elapsed(), store, &mut latched);
                let changed = last_frame.as_deref() != Some(frame.as_slice());
                let due = last_send.is_none_or(|t| t.elapsed() >= KEEPALIVE_INTERVAL);
                if changed || due {
                    if let Err(e) = port.write_all(&frame).await {
                        error!("control write failed on interceptor device: {e}");
                        return false; // reconnect
                    }
                    last_frame = Some(frame);
                    last_send = Some(Instant::now());
                }
            }
            result = port.read(&mut buf) => {
                match result {
                    Ok(0) => return false, // EOF
                    Ok(n) => {
                        let now = Utc::now().timestamp_nanos_opt().unwrap_or_default();
                        for event in decoder.push(&buf[..n], now) {
                            debug!("decoded interceptor event: {event}");
                            let _ = tx.send(event); // lagging/absent store must not stall reads
                        }
                    }
                    Err(e) => {
                        error!("read error on interceptor device: {e}");
                        return false;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_hysteresis() {
        // Active while throttle > 1450, releasing at 1400 (hysteresis band).
        let g = Gate {
            kind: 0,
            field: 0,
            cmp: GateCmp::Gt,
            threshold: 1450.0,
            release: 1400.0,
        };
        // Rising edge: only crossing the threshold turns it on.
        assert!(!g.holds(1445.0, false)); // below threshold, off -> stays off
        assert!(g.holds(1451.0, false)); // above threshold -> on
        // While latched on, it holds through the band down to the release bound.
        assert!(g.holds(1420.0, true)); // in band, latched -> still on
        assert!(!g.holds(1399.0, true)); // below release -> off
        // After releasing, it needs to exceed the threshold again (not just the band).
        assert!(!g.holds(1420.0, false)); // in band, not latched -> off
    }

    #[test]
    fn signal_store_tracks_received_only() {
        let store = SignalStore::new();
        let received = InterceptorEvent::Crsf {
            stage: Stage::Received,
            seq: 0,
            fw_timestamp_us: 0,
            emit_seq: 0,
            channels: [1500; 16],
            timestamp: 0,
        };
        store.update(&received);
        assert_eq!(store.get(frame_type::CRSF, 2), Some(1500));

        // A tampered frame must not overwrite the golden value.
        let tampered = InterceptorEvent::Crsf {
            stage: Stage::Tampered,
            seq: 0,
            fw_timestamp_us: 0,
            emit_seq: 0,
            channels: [172; 16],
            timestamp: 0,
        };
        store.update(&tampered);
        assert_eq!(store.get(frame_type::CRSF, 2), Some(1500));
    }
}
