//! Shared types for the power measurement service.
//!
//! This mirrors `rpm-uavfuzz-shared` so that downstream consumers (RPC clients, fuzzing harnesses, dashboards) can depend on a single event definition.

use serde::{Deserialize, Serialize};

/// Events emitted by the power measurement pipeline.
///
/// The variant layout intentionally matches the shape of `RpmEvent` so both streams can be handled uniformly by downstream consumers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PowerEvent {
    /// A single INA260 sample.
    ///
    /// All values are SI units, as decoded from the fixed LSB weights of the INA260 (1.25 mV, 1.25 mA and 10 mW respectively).
    Read {
        /// Bus voltage in volts.
        voltage_v: f32,
        /// Current in amperes.
        /// Negative values indicate current flowing into the IN+ terminal (the INA260 current register is two's complement).
        current_a: f32,
        /// Power in watts.
        /// The INA260 computes this internally; it is not the product of the two values above and may differ slightly.
        power_w: f32,
        /// Host-side receive timestamp, nanoseconds since the UNIX epoch.
        ///
        /// NOTE: this is the time the frame was *parsed*, not the time the sample was taken on the Pico.
        timestamp: i64,
    },
}

impl PowerEvent {
    /// Convenience accessor for the sample timestamp.
    pub fn timestamp(&self) -> i64 {
        match self {
            PowerEvent::Read { timestamp, .. } => *timestamp,
        }
    }
}

