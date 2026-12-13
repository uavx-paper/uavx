pub mod frame;
pub mod store;

use serde::{Deserialize, Serialize};

/// Provenance of an interceptor event, stored as a tag so golden (received) and tampered (as re-transmitted during an attack) values can be compared.
/// In decode-passthrough mode every event is `Received`. In attack mode the interceptor emits the `Received` value for each frame plus, when the frame is forwarded (possibly modified), the `Tampered` value.
/// Dropped frames yield only a `Received` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Stage {
    Received,
    Tampered,
}

impl Stage {
    /// InfluxDB tag value.
    pub fn as_tag(&self) -> &'static str {
        match self {
            Stage::Received => "received",
            Stage::Tampered => "tampered",
        }
    }

    /// Decodes the on-wire stage byte (0 = received, 1 = tampered).
    pub fn from_u8(b: u8) -> Stage {
        if b == 1 {
            Stage::Tampered
        } else {
            Stage::Received
        }
    }
}

/// A decoded event produced by one of the interceptors (CRSF, DShot, IRC Tramp, UBX) and forwarded to the orchestrator for persistence in the time-series database.
/// The `timestamp` field is nanoseconds since the Unix epoch and is stamped by the orchestrator when the frame is received.
/// The interceptors themselves have no wall clock.
/// The `stage` field tags the value as received or tampered.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum InterceptorEvent {
    /// DShot: the four per-motor commanded values (throttle/command, 0..=2047).
    DShot {
        stage: Stage,
        seq: u16,
        fw_timestamp_us: u32,
        emit_seq: u32,
        m1: f32,
        m2: f32,
        m3: f32,
        m4: f32,
        timestamp: i64,
    },
    /// CRSF RC-channels-packed (`0x16`): the 16 unpacked channel values, in the standard 11-bit CRSF tick range (172..=1811, mid 992).
    Crsf {
        stage: Stage,
        seq: u16,
        fw_timestamp_us: u32,
        emit_seq: u32,
        channels: [u16; 16],
        timestamp: i64,
    },
    /// IRC Tramp VTX state.
    IrcTramp {
        stage: Stage,
        seq: u16,
        fw_timestamp_us: u32,
        emit_seq: u32,
        frequency_mhz: u16,
        power_mw: u16,
        temperature_c: u16,
        timestamp: i64,
    },
    /// A single per-frame DShot event (one motor, one frame), emitted only for an attacked motor at a decimated rate.
    /// Unlike [`DShot`] (a rate-limited aggregate of all four motors) this pairs a received frame with its tampered copy by `seq`, so `fw_timestamp_us` diffs give exact latency.
    DShotFrame {
        stage: Stage,
        seq: u16,
        fw_timestamp_us: u32,
        emit_seq: u32,
        port: u8, // motor index 0..=3 (esc1..esc4)
        value: u16,
        timestamp: i64,
    },
    /// UBX `NAV-PVT` subset.
    Ubx {
        stage: Stage,
        seq: u16,
        fw_timestamp_us: u32,
        emit_seq: u32,
        fix_type: u8,
        num_sv: u8,
        longitude: i32,
        latitude: i32,
        height_mm: i32,
        ground_speed_mm_s: i32,
        timestamp: i64,
    },

    /// CRSF flight-mode telemetry from the FC (frame 0x21): the current mode string (e.g. "ACRO", "ANGL", "!FS!" = failsafe).
    /// Not a received/tampered pair, so it carries no stage/seq; `fw_timestamp_us` is the interceptor's clock when it read the frame.
    CrsfFlightMode {
        fw_timestamp_us: u32,
        emit_seq: u32,
        mode: String,
        timestamp: i64,
    },
}

impl InterceptorEvent {
    pub fn init_read() -> Self {
        Self::DShot {
            stage: Stage::Received,
            seq: 0,
            fw_timestamp_us: 0,
            emit_seq: 0,
            m1: 0f32,
            m2: 0f32,
            m3: 0f32,
            m4: 0f32,
            timestamp: 0i64,
        }
    }
}

use std::fmt;

impl fmt::Display for InterceptorEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InterceptorEvent::DShot {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                m1,
                m2,
                m3,
                m4,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::DShot {{ stage: {:?}, seq: {}, fw_timestamp_us: {}, m1: {:.2}, m2: {:.2}, m3: {:.2}, m4: {:.2}, timestamp: {} }}",
                stage, seq, fw_timestamp_us, m1, m2, m3, m4, timestamp
            ),
            InterceptorEvent::Crsf {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                channels,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::Crsf {{ stage: {:?}, seq: {}, fw_timestamp_us: {}, channels: {:?}, timestamp: {} }}",
                stage, seq, fw_timestamp_us, channels, timestamp
            ),
            InterceptorEvent::IrcTramp {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                frequency_mhz,
                power_mw,
                temperature_c,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::IrcTramp {{ stage: {:?}, seq: {}, fw_timestamp_us: {}, frequency_mhz: {}, power_mw: {}, temperature_c: {}, timestamp: {} }}",
                stage, seq, fw_timestamp_us, frequency_mhz, power_mw, temperature_c, timestamp
            ),
            InterceptorEvent::DShotFrame {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                port,
                value,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::DShotFrame {{ stage: {:?}, seq: {}, fw_timestamp_us: {}, port: {}, value: {}, timestamp: {} }}",
                stage, seq, fw_timestamp_us, port, value, timestamp
            ),
            InterceptorEvent::Ubx {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                fix_type,
                num_sv,
                longitude,
                latitude,
                height_mm,
                ground_speed_mm_s,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::Ubx {{ stage: {:?}, seq: {}, fw_timestamp_us: {}, fix_type: {}, num_sv: {}, longitude: {}, latitude: {}, height_mm: {}, ground_speed_mm_s: {}, timestamp: {} }}",
                stage,
                seq,
                fw_timestamp_us,
                fix_type,
                num_sv,
                longitude,
                latitude,
                height_mm,
                ground_speed_mm_s,
                timestamp
            ),
            InterceptorEvent::CrsfFlightMode {
                fw_timestamp_us,
                emit_seq: _,
                mode,
                timestamp,
            } => write!(
                f,
                "InterceptorEvent::CrsfFlightMode {{ fw_timestamp_us: {}, mode: {:?}, timestamp: {} }}",
                fw_timestamp_us, mode, timestamp
            ),
        }
    }
}
