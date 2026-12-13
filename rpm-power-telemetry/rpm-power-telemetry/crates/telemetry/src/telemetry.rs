use bytes::{Buf, BytesMut};
use log::{error, trace, warn};
use power_uavfuzz_shared::PowerEvent;
use rpm_uavfuzz_shared::RpmEvent;
use std::time::{SystemTime, SystemTimeError, UNIX_EPOCH};
use std::{array::TryFromSliceError, path::PathBuf};
use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::broadcast::Sender,
};
use tokio_serial::SerialPortBuilderExt;
use tokio_util::sync::CancellationToken;

#[derive(Error, Debug)]
pub enum TelemetryError {
    #[error("Fatal error.")]
    FatalError,
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    TokioSerialErr(#[from] tokio_serial::Error),
    #[error(transparent)]
    TokioJoinErr(#[from] tokio::task::JoinError),
    #[error(transparent)]
    TryFromSliceErr(#[from] TryFromSliceError),
    #[error(transparent)]
    SystemTimeError(#[from] SystemTimeError),
}

// ---------------------------------------------------------------------------------------------------------
// Wire format (see `send_float_packet()` in the Pico firmware)
//
//   RPM   : 0xAA | 4x float32 LE | XOR | '\n'   (19 bytes)
//   POWER : 0xAB | 3x float32 LE | XOR | '\n'   (15 bytes)
//
// Both frame types share one UART, interleaved with `printf` text when the firmware is built with DEBUG=1. 
// A single reader owns the port and dispatches on the magic byte.
// ---------------------------------------------------------------------------------------------------------
const RPM_MAGIC: u8 = 0xAA;
const RPM_FLOATS: usize = 4;
const POWER_MAGIC: u8 = 0xAB;
const POWER_FLOATS: usize = 3;

const MAGIC_SIZE: usize = 1;
const FLOAT_SIZE: usize = 4;
const CHECKSUM_SIZE: usize = 1;
const NEWLINE_SIZE: usize = 1;

const RPM_PACKET_SIZE: usize = MAGIC_SIZE + RPM_FLOATS * FLOAT_SIZE + CHECKSUM_SIZE + NEWLINE_SIZE;
const POWER_PACKET_SIZE: usize =
    MAGIC_SIZE + POWER_FLOATS * FLOAT_SIZE + CHECKSUM_SIZE + NEWLINE_SIZE;

const READ_BUFFER_SIZE: usize = 4096;
const RING_BUFFER_CAPACITY: usize = 8192;

/// Plausibility gates. 
/// A 1-byte magic plus an 8-bit XOR checksum is weak framing, 
/// so decoded values outside the hardware's operating range are rejected rather than written to the database.
const MAX_ABS_RPM: f32 = 20_000.0;
const MAX_BUS_VOLTAGE_V: f32 = 40.0;
const MAX_CURRENT_A: f32 = 16.0;
const MAX_POWER_W: f32 = 430.0;

/// One decoded frame from the shared stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Frame {
    Rpm(RpmEvent),
    Power(PowerEvent),
}

/// Reads the Pico telemetry stream and publishes both event types.
pub struct TelemetryReader {
    device: PathBuf,
    baud_rate: u32,
    rpm_tx: Sender<RpmEvent>,
    power_tx: Sender<PowerEvent>,
}

impl TelemetryReader {
    pub fn new(
        device: PathBuf,
        baud_rate: u32,
        rpm_tx: Sender<RpmEvent>,
        power_tx: Sender<PowerEvent>,
    ) -> Result<Self, TelemetryError> {
        trace!(
            "Creating new telemetry reader [device={}, baud-rate={}].",
            device.display(),
            baud_rate
        );
        Ok(TelemetryReader {
            device,
            baud_rate,
            rpm_tx,
            power_tx,
        })
    }

    pub async fn start(&self, cancel: CancellationToken) -> Result<(), TelemetryError> {
        trace!(
            "Opening serial device [device={}, baud-rate={}].",
            self.device.display(),
            self.baud_rate
        );
        let mut port =
            tokio_serial::new(self.device.to_string_lossy(), self.baud_rate).open_native_async()?;

        let mut buffer = BytesMut::with_capacity(RING_BUFFER_CAPACITY);
        let mut read_buf = [0u8; READ_BUFFER_SIZE];
        loop {
            tokio::select! {

            result = port.read(&mut read_buf) => {
                match result {
                    Ok(n) if n > 0 => {
                        buffer.extend_from_slice(&read_buf[..n]);

                        while let Some((frame_opt, advance)) = Self::parse_frame(&buffer)? {
                            buffer.advance(advance);
                            match frame_opt {
                                // A send error only means nobody is subscribed yet; that must not kill the reader.
                                Some(Frame::Rpm(e)) => {
                                    if let Err(e) = self.rpm_tx.send(e) {
                                        trace!("No active RPM subscribers: {e}.");
                                    }
                                }
                                Some(Frame::Power(e)) => {
                                    if let Err(e) = self.power_tx.send(e) {
                                        trace!("No active power subscribers: {e}.");
                                    }
                                }
                                None => {}
                            }
                        }

                        if buffer.len() > RING_BUFFER_CAPACITY {
                            let excess = buffer.len() - RING_BUFFER_CAPACITY;
                            warn!("Telemetry buffer overflow, discarding {excess} stale bytes.");
                            buffer.advance(excess);
                        }
                    },
                    Ok(_) => {
                        // Nothing to read :(
                    }
                    Err(e) => {
                        error!("Error reading from serial port: {e}.");
                        break;
                    }
                }
            }
            _ = cancel.cancelled() => {
                    trace!(
                        "Shutting down telemetry reader [device={}, baud-rate={}].",
                        self.device.display(),
                        self.baud_rate
                    );
                    break;
            }
            }
        }
        port.shutdown().await?;
        trace!("Shutdown of serial device finished.");
        Ok(())
    }

    #[inline(always)]
    fn calc_checksum(payload: &[u8]) -> u8 {
        payload.iter().fold(0, |acc, &b| acc ^ b)
    }

    /// Validates a candidate frame at `start` and decodes its floats.
    /// Returns `None` if the checksum or terminator does not match.
    #[inline]
    fn decode_floats<const N: usize>(
        buffer: &[u8],
        start: usize,
    ) -> Result<Option<[f32; N]>, TelemetryError> {
        let payload_start = start + MAGIC_SIZE;
        let payload_end = payload_start + N * FLOAT_SIZE;
        let payload = &buffer[payload_start..payload_end];

        if buffer[payload_end + CHECKSUM_SIZE] != b'\n' {
            return Ok(None);
        }
        if buffer[payload_end] != Self::calc_checksum(payload) {
            return Ok(None);
        }

        let mut out = [0.0f32; N];
        for (i, v) in out.iter_mut().enumerate() {
            let s = i * FLOAT_SIZE;
            *v = f32::from_le_bytes(payload[s..s + FLOAT_SIZE].try_into()?);
        }
        Ok(Some(out))
    }

    #[inline]
    fn now_nanos() -> Result<i64, TelemetryError> {
        Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as i64)
    }

    /// Parse a single frame of either type from the front of the buffer.
    ///
    /// Returns:
    /// * `Ok(None)` — need more bytes.
    /// * `Ok(Some((Some(frame), n)))` — decoded a frame, advance `n`.
    /// * `Ok(Some((None, n)))` — `n` bytes are garbage, discard them.
    ///
    /// `advance` is always > 0 when `Some` is returned, so the caller's drain loop cannot spin.
    /// Both frame types share this single advance decision, which is why they must not be parsed by two independent scanners.
    #[inline]
    fn parse_frame(buffer: &[u8]) -> Result<Option<(Option<Frame>, usize)>, TelemetryError> {
        if buffer.is_empty() {
            return Ok(None);
        }

        // First candidate of either type.
        let magic_index = match buffer
            .iter()
            .position(|&b| b == RPM_MAGIC || b == POWER_MAGIC)
        {
            Some(i) => i,
            None => return Ok(Some((None, buffer.len()))),
        };

        let is_rpm = buffer[magic_index] == RPM_MAGIC;
        let needed = if is_rpm {
            RPM_PACKET_SIZE
        } else {
            POWER_PACKET_SIZE
        };

        if buffer.len() - magic_index < needed {
            // Drop leading garbage now so it cannot accumulate, then wait.
            return if magic_index > 0 {
                Ok(Some((None, magic_index)))
            } else {
                Ok(None)
            };
        }

        if is_rpm {
            if let Some(rpms) = Self::decode_floats::<RPM_FLOATS>(buffer, magic_index)? {
                if rpms.iter().all(|r| r.is_finite() && r.abs() <= MAX_ABS_RPM) {
                    let [m1, m2, m3, m4] = rpms;
                    trace!("RPM: [{m1}, {m2}, {m3}, {m4}]");
                    let event = RpmEvent::Read {
                        m1,
                        m2,
                        m3,
                        m4,
                        timestamp: Self::now_nanos()?,
                    };
                    return Ok(Some((Some(Frame::Rpm(event)), magic_index + needed)));
                }
                trace!("Discarding implausible RPM frame: {rpms:?}");
            }
        } else if let Some(vals) = Self::decode_floats::<POWER_FLOATS>(buffer, magic_index)? {
            let [voltage_v, current_a, power_w] = vals;
            let plausible = voltage_v.is_finite()
                && current_a.is_finite()
                && power_w.is_finite()
                && (0.0..=MAX_BUS_VOLTAGE_V).contains(&voltage_v)
                && current_a.abs() <= MAX_CURRENT_A
                && (0.0..=MAX_POWER_W).contains(&power_w);
            if plausible {
                trace!("POWER: [{voltage_v} V, {current_a} A, {power_w} W]");
                let event = PowerEvent::Read {
                    voltage_v,
                    current_a,
                    power_w,
                    timestamp: Self::now_nanos()?,
                };
                return Ok(Some((Some(Frame::Power(event)), magic_index + needed)));
            }
            trace!("Discarding implausible power frame: {vals:?}");
        }

        // Not a real frame: this magic byte was payload data of something else.
        Ok(Some((None, magic_index + 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(magic: u8, values: &[f32]) -> Vec<u8> {
        let mut payload = Vec::new();
        for v in values {
            payload.extend_from_slice(&v.to_le_bytes());
        }
        let mut out = vec![magic];
        out.extend_from_slice(&payload);
        out.push(TelemetryReader::calc_checksum(&payload));
        out.push(b'\n');
        out
    }

    fn rpm(v: [f32; 4]) -> Vec<u8> {
        build(RPM_MAGIC, &v)
    }
    fn power(v: [f32; 3]) -> Vec<u8> {
        build(POWER_MAGIC, &v)
    }

    fn drain(mut buf: &[u8]) -> Vec<Frame> {
        let mut out = Vec::new();
        while let Some((frame, advance)) = TelemetryReader::parse_frame(buf).unwrap() {
            assert!(advance > 0, "zero advance would spin");
            buf = &buf[advance..];
            if let Some(f) = frame {
                out.push(f);
            }
        }
        out
    }

    fn split(frames: &[Frame]) -> (Vec<[f32; 4]>, Vec<[f32; 3]>) {
        let mut r = Vec::new();
        let mut p = Vec::new();
        for f in frames {
            match f {
                Frame::Rpm(RpmEvent::Read { m1, m2, m3, m4, .. }) => r.push([*m1, *m2, *m3, *m4]),
                Frame::Power(PowerEvent::Read {
                    voltage_v,
                    current_a,
                    power_w,
                    ..
                }) => p.push([*voltage_v, *current_a, *power_w]),
            }
        }
        (r, p)
    }

    #[test]
    fn packet_sizes_match_firmware() {
        assert_eq!(RPM_PACKET_SIZE, 19);
        assert_eq!(POWER_PACKET_SIZE, 15);
    }

    #[test]
    fn decodes_both_types_from_one_stream() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"rpm_0: 0.00, rpm_1: 0.00\n");
        buf.extend_from_slice(&rpm([1200.5, -300.25, 0.0, 7500.0]));
        buf.extend_from_slice(b"ina260: 11.461 V, 0.546 A, 6.260 W\n");
        buf.extend_from_slice(&power([11.461, 0.546, 6.26]));

        let (r, p) = split(&drain(&buf));
        assert_eq!(r, vec![[1200.5, -300.25, 0.0, 7500.0]]);
        assert_eq!(p, vec![[11.461, 0.546, 6.26]]);
    }

    #[test]
    fn one_type_does_not_starve_the_other() {
        let mut buf = Vec::new();
        for i in 0..50 {
            buf.extend_from_slice(&rpm([i as f32; 4]));
            buf.extend_from_slice(&power([12.0, 1.0, 12.0]));
        }
        let (r, p) = split(&drain(&buf));
        assert_eq!(r.len(), 50);
        assert_eq!(p.len(), 50);
    }

    #[test]
    fn a_corrupt_frame_does_not_lose_the_next_one() {
        let mut buf = rpm([1.0, 2.0, 3.0, 4.0]);
        buf[17] ^= 0xFF; // break the RPM checksum
        buf.extend_from_slice(&power([12.0, 1.0, 12.0]));
        buf.extend_from_slice(&rpm([5.0, 6.0, 7.0, 8.0]));

        let (r, p) = split(&drain(&buf));
        assert_eq!(r, vec![[5.0, 6.0, 7.0, 8.0]]);
        assert_eq!(p, vec![[12.0, 1.0, 12.0]]);
    }

    #[test]
    fn rejects_implausible_values() {
        assert!(drain(&rpm([1.0e9, 0.0, 0.0, 0.0])).is_empty());
        assert!(drain(&power([1000.0, 1.0, 12.0])).is_empty());
        assert!(drain(&power([12.0, 1.0, f32::NAN])).is_empty());
    }

    #[test]
    fn waits_for_partial_frames() {
        let full = rpm([1.0, 2.0, 3.0, 4.0]);
        let (head, tail) = full.split_at(11);
        assert!(drain(head).is_empty());
        let mut buf = head.to_vec();
        buf.extend_from_slice(tail);
        assert_eq!(drain(&buf).len(), 1);
    }

    #[test]
    fn handles_byte_at_a_time_delivery() {
        let mut stream = Vec::new();
        stream.extend_from_slice(b"boot\n");
        for i in 0..20 {
            stream.extend_from_slice(&rpm([i as f32; 4]));
            stream.extend_from_slice(&power([12.0, 2.0, 24.0]));
        }

        let mut buf: Vec<u8> = Vec::new();
        let mut frames = Vec::new();
        for byte in stream {
            buf.push(byte);
            while let Some((f, adv)) = TelemetryReader::parse_frame(&buf).unwrap() {
                assert!(adv > 0);
                buf.drain(..adv);
                if let Some(f) = f {
                    frames.push(f);
                }
            }
        }
        let (r, p) = split(&frames);
        assert_eq!(r.len(), 20);
        assert_eq!(p.len(), 20);
    }
}
