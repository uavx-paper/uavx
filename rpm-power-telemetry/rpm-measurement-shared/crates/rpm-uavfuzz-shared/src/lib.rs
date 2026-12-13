//! Shared types for the RPM measurement service.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RpmEvent {
    Read {
        /// RPM of motor 1.
        m1: f32,
        /// RPM of motor 2.
        m2: f32,
        /// RPM of motor 3.
        m3: f32,
        /// RPM of motor 4.
        m4: f32,
        /// Host-side receive timestamp, nanoseconds since the UNIX epoch.
        ///
        /// NOTE: this is the time the frame was *parsed*, not the time the sample was taken on the Pico.
        timestamp: i64,
    },
}

impl RpmEvent {
    pub fn init_read() -> Self {
        Self::Read {
            m1: 0f32,
            m2: 0f32,
            m3: 0f32,
            m4: 0f32,
            timestamp: 0i64,
        }
    }
}

use std::fmt;

impl fmt::Display for RpmEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RpmEvent::Read {
                m1,
                m2,
                m3,
                m4,
                timestamp,
            } => {
                write!(
                    f,
                    "RpmEvent::Read {{ m1: {:.2}, m2: {:.2}, m3: {:.2}, m4: {:.2}, timestamp: {} }}",
                    m1, m2, m3, m4, timestamp
                )
            }
        }
    }
}
