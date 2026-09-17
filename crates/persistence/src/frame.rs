//! Shared binary framing for the interceptor -> orchestrator telemetry link.
//!
//! Wire format (identical on the Pico firmware side):
//!
//! ```text
//! [0]      SYNC  = 0x7E
//! [1]      TYPE  (see `frame_type`)
//! [2]      LEN   (payload length, bytes)
//! [3..3+L] PAYLOAD (little-endian fixed fields per type)
//! [3+L]    CRC8  (DVB-S2, poly 0xD5) over TYPE + LEN + PAYLOAD
//! ```
//!
//! The stream is a raw byte channel (USB-CDC), so frames may be split across reads or preceded by noise.
//! [`FrameDecoder`] buffers bytes, scans for the sync byte, validates the CRC, and resynchronises on any mismatch.

use crate::{InterceptorEvent, Stage};

pub const SYNC: u8 = 0x7E;

/// On-wire stage tag bytes (first byte of every interceptor-event payload).
pub const STAGE_RECEIVED: u8 = 0;
pub const STAGE_TAMPERED: u8 = 1;

/// Every interceptor-event payload begins with a fixed header, identical to `telem_put_header` in `interceptors/common/telemetry.h`:
///   `[0] stage  [1..3) seq (u16 LE)  [3..7) fw_ts_us (u32 LE)`
/// followed by the type-specific fields.
/// `seq` pairs a received frame with its tampered copy;
/// `fw_ts_us` is the interceptor's microsecond clock at emit time, so a paired tampered/received `fw_ts_us` difference is the exact injected latency.
pub const EVENT_HEADER_LEN: usize = 11;

/// Interceptor/event type byte.
pub mod frame_type {
    pub const DSHOT: u8 = 0x01;
    pub const CRSF: u8 = 0x02;
    pub const IRC_TRAMP: u8 = 0x03;
    pub const UBX: u8 = 0x04;
    /// Per-frame DShot event (one motor, one frame): header + [port:u8][value:u16].
    pub const DSHOT_FRAME: u8 = 0x05;
}

/// Upper bound on a plausible payload length; anything larger means the sync byte was spurious, so we drop it and resync.
const MAX_PAYLOAD: usize = 64;

/// CRC-8/DVB-S2 (polynomial 0xD5), matching the interceptor firmware and the CRSF protocol.
pub fn crc8_dvb_s2(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if crc & 0x80 != 0 {
                crc = (crc << 1) ^ 0xD5;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Builds a complete framed message (used by tests and to document the format).
pub fn build_frame(type_byte: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 4);
    out.push(SYNC);
    out.push(type_byte);
    out.push(payload.len() as u8);
    out.extend_from_slice(payload);
    out.push(crc8_dvb_s2(&out[1..]));
    out
}

// -----------------------------------------------------------------------------------
// Host -> interceptor control protocol (mirrors interceptors/common/decode_control.h)
// -----------------------------------------------------------------------------------

/// Control-frame sync byte (distinct from the telemetry `SYNC`).
pub const CTRL_SYNC: u8 = 0xAC;

/// Control command bytes.
pub mod ctrl_cmd {
    pub const PASSTHROUGH: u8 = 0x00;
    pub const DECODE: u8 = 0x01;
    pub const IDENTIFY: u8 = 0x02;
    pub const ATTACK: u8 = 0x03;
    pub const ATTACK_CLEAR: u8 = 0x04;
}

/// Attack primitive codes.
pub mod primitive {
    pub const DROP: u8 = 0;
    pub const SCALE: u8 = 1;
    pub const BIAS: u8 = 2;
    pub const DELAY: u8 = 3;
    pub const REPLAY: u8 = 4;
}

/// Frame selector kinds.
pub mod selector {
    pub const ALL_FRAMES: u8 = 0;
    pub const EVERY_N: u8 = 1;
}

/// Whole-frame / default field marker.
pub const ATK_FIELD_DEFAULT: u8 = 0xFF;

/// Telemetry type of the identity reply to an IDENTIFY command.
pub const TELEM_TYPE_IDENTITY: u8 = 0x10;

/// CRSF flight-mode telemetry (FC frame 0x21). Payload is the event header + a fixed 16-byte, NUL-padded ASCII mode string. Must match `telemetry.h`.
pub const TELEM_TYPE_CRSF_FLIGHTMODE: u8 = 0x11;
const CRSF_MODE_LEN: usize = 16;

/// One configured attack. Serialises to exactly [`AttackDesc::SIZE`] bytes, little-endian, matching the packed `attack_desc_t` in the firmware.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackDesc {
    pub port: u8,
    pub primitive: u8,
    pub field: u8,
    pub selector_kind: u8,
    pub selector_n: u32,
    pub count: u32,
    pub factor: f32,
    pub bias: i32,
    pub delay_us: u32,
}

impl AttackDesc {
    pub const SIZE: usize = 24;

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut b = [0u8; Self::SIZE];
        b[0] = self.port;
        b[1] = self.primitive;
        b[2] = self.field;
        b[3] = self.selector_kind;
        b[4..8].copy_from_slice(&self.selector_n.to_le_bytes());
        b[8..12].copy_from_slice(&self.count.to_le_bytes());
        b[12..16].copy_from_slice(&self.factor.to_le_bytes());
        b[16..20].copy_from_slice(&self.bias.to_le_bytes());
        b[20..24].copy_from_slice(&self.delay_us.to_le_bytes());
        b
    }

    /// Inverse of [`to_bytes`], used in tests to verify the round-trip.
    pub fn from_bytes(b: &[u8; Self::SIZE]) -> Self {
        let u32le = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        Self {
            port: b[0],
            primitive: b[1],
            field: b[2],
            selector_kind: b[3],
            selector_n: u32le(&b[4..8]),
            count: u32le(&b[8..12]),
            factor: f32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            bias: i32::from_le_bytes([b[16], b[17], b[18], b[19]]),
            delay_us: u32le(&b[20..24]),
        }
    }
}

/// Builds a control frame: `[CTRL_SYNC][CMD][LEN][payload][CRC8 over CMD..payload]`.
pub fn control_frame(cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(payload.len() + 4);
    v.push(CTRL_SYNC);
    v.push(cmd);
    v.push(payload.len() as u8);
    v.extend_from_slice(payload);
    v.push(crc8_dvb_s2(&v[1..])); // CRC over CMD + LEN + payload
    v
}

/// Builds an ATTACK control frame carrying `[n_attacks][desc]*n`.
pub fn attack_frame(descs: &[AttackDesc]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(1 + descs.len() * AttackDesc::SIZE);
    payload.push(descs.len() as u8);
    for d in descs {
        payload.extend_from_slice(&d.to_bytes());
    }
    control_frame(ctrl_cmd::ATTACK, &payload)
}

/// Scans a byte buffer for an identity reply frame and returns the kind byte.
/// Identity frame: telemetry `[SYNC][0x10][0x01][kind][CRC]`.
pub fn parse_identity(buf: &[u8]) -> Option<u8> {
    if buf.len() < 5 {
        return None;
    }
    for i in 0..=buf.len() - 5 {
        if buf[i] == SYNC && buf[i + 1] == TELEM_TYPE_IDENTITY && buf[i + 2] == 1 {
            // CRC over type + len + payload = buf[i+1 ..= i+3].
            if crc8_dvb_s2(&buf[i + 1..i + 4]) == buf[i + 4] {
                return Some(buf[i + 3]);
            }
        }
    }
    None
}

/// Expected payload length for a known type, or `None` if the type is unknown.
fn expected_len(type_byte: u8) -> Option<usize> {
    // All interceptor-event payloads begin with the EVENT_HEADER_LEN-byte header
    // (stage + seq + fw_ts_us), then the type-specific fields.
    Some(
        EVENT_HEADER_LEN
            + match type_byte {
                frame_type::DSHOT => 8,                      // 4 × u16
                frame_type::CRSF => 32,                      // 16 × u16
                frame_type::IRC_TRAMP => 6,                  // 3 × u16
                frame_type::UBX => 18,                       // u8 + u8 + 4 × i32
                frame_type::DSHOT_FRAME => 3,                // port(u8) + value(u16)
                TELEM_TYPE_CRSF_FLIGHTMODE => CRSF_MODE_LEN, // fixed NUL-padded mode string
                _ => return None,
            },
    )
}

fn u16_le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn i32_le(b: &[u8]) -> i32 {
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Parses a validated payload (type known, length and CRC already checked) into an [`InterceptorEvent`], stamping it with `timestamp` (ns since epoch).
/// Every interceptor-event payload begins with the [`EVENT_HEADER_LEN`]-byte header (stage + seq + firmware timestamp); the type-specific fields follow.
pub fn parse_payload(type_byte: u8, payload: &[u8], timestamp: i64) -> Option<InterceptorEvent> {
    let stage = Stage::from_u8(payload[0]);
    let seq = u16_le(&payload[1..3]);
    let fw_timestamp_us = u32_le(&payload[3..7]);
    let emit_seq = u32_le(&payload[7..11]);
    let p = &payload[EVENT_HEADER_LEN..]; // type-specific fields follow the header
    match type_byte {
        frame_type::DSHOT => Some(InterceptorEvent::DShot {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            m1: u16_le(&p[0..2]) as f32,
            m2: u16_le(&p[2..4]) as f32,
            m3: u16_le(&p[4..6]) as f32,
            m4: u16_le(&p[6..8]) as f32,
            timestamp,
        }),
        frame_type::CRSF => {
            let mut channels = [0u16; 16];
            for (i, ch) in channels.iter_mut().enumerate() {
                *ch = u16_le(&p[i * 2..i * 2 + 2]);
            }
            Some(InterceptorEvent::Crsf {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq,
                channels,
                timestamp,
            })
        }
        frame_type::IRC_TRAMP => Some(InterceptorEvent::IrcTramp {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            frequency_mhz: u16_le(&p[0..2]),
            power_mw: u16_le(&p[2..4]),
            temperature_c: u16_le(&p[4..6]),
            timestamp,
        }),
        frame_type::UBX => Some(InterceptorEvent::Ubx {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            fix_type: p[0],
            num_sv: p[1],
            longitude: i32_le(&p[2..6]),
            latitude: i32_le(&p[6..10]),
            height_mm: i32_le(&p[10..14]),
            ground_speed_mm_s: i32_le(&p[14..18]),
            timestamp,
        }),
        frame_type::DSHOT_FRAME => Some(InterceptorEvent::DShotFrame {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            port: p[0],
            value: u16_le(&p[1..3]),
            timestamp,
        }),
        TELEM_TYPE_CRSF_FLIGHTMODE => {
            // Fixed NUL-padded ASCII; take bytes up to the first NUL.
            let end = p.iter().position(|&b| b == 0).unwrap_or(p.len());
            Some(InterceptorEvent::CrsfFlightMode {
                fw_timestamp_us,
                emit_seq,
                mode: String::from_utf8_lossy(&p[..end]).into_owned(),
                timestamp,
            })
        }
        _ => None,
    }
}

/// Incremental, resynchronising decoder for the interceptor byte stream.
#[derive(Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds newly read bytes and returns every complete, CRC-valid frame that became available, each stamped with `now` (ns since epoch).
    pub fn push(&mut self, bytes: &[u8], now: i64) -> Vec<InterceptorEvent> {
        self.buf.extend_from_slice(bytes);
        let mut events = Vec::new();

        loop {
            // Drop any leading noise up to the first sync byte.
            match self.buf.iter().position(|&b| b == SYNC) {
                Some(0) => {}
                Some(pos) => {
                    self.buf.drain(0..pos);
                }
                None => {
                    self.buf.clear();
                    break;
                }
            }

            // Need at least SYNC + TYPE + LEN.
            if self.buf.len() < 3 {
                break;
            }

            let type_byte = self.buf[1];
            let len = self.buf[2] as usize;

            // Reject implausible headers: unknown type, oversized, or a length that disagrees with the known type. Treat as a false sync.
            let bad_header = len > MAX_PAYLOAD
                || match expected_len(type_byte) {
                    Some(exp) => exp != len,
                    None => true,
                };
            if bad_header {
                self.buf.drain(0..1);
                continue;
            }

            let frame_len = 3 + len + 1; // SYNC + TYPE + LEN + payload + CRC
            if self.buf.len() < frame_len {
                break; // wait for the rest of the frame
            }

            let crc_calc = crc8_dvb_s2(&self.buf[1..3 + len]);
            let crc_rx = self.buf[3 + len];
            if crc_calc != crc_rx {
                // Corrupt frame — skip this sync byte and rescan.
                self.buf.drain(0..1);
                continue;
            }

            if let Some(event) = parse_payload(type_byte, &self.buf[3..3 + len], now) {
                events.push(event);
            }
            self.buf.drain(0..frame_len);
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attack_desc_round_trip() {
        let d = AttackDesc {
            port: 2,
            primitive: primitive::SCALE,
            field: 5,
            selector_kind: selector::EVERY_N,
            selector_n: 3,
            count: 20,
            factor: 0.5,
            bias: -100,
            delay_us: 100_000,
        };
        let bytes = d.to_bytes();
        assert_eq!(bytes.len(), AttackDesc::SIZE);
        assert_eq!(AttackDesc::from_bytes(&bytes), d);
    }

    #[test]
    fn control_frame_crc_and_layout() {
        let f = control_frame(ctrl_cmd::DECODE, &[]);
        assert_eq!(f[0], CTRL_SYNC);
        assert_eq!(f[1], ctrl_cmd::DECODE);
        assert_eq!(f[2], 0); // LEN
        assert_eq!(f[3], crc8_dvb_s2(&[ctrl_cmd::DECODE, 0]));

        let descs = [AttackDesc {
            port: 0,
            primitive: primitive::DROP,
            field: ATK_FIELD_DEFAULT,
            selector_kind: selector::ALL_FRAMES,
            selector_n: 0,
            count: 20,
            factor: 1.0,
            bias: 0,
            delay_us: 0,
        }];
        let af = attack_frame(&descs);
        assert_eq!(af[1], ctrl_cmd::ATTACK);
        assert_eq!(af[2] as usize, 1 + AttackDesc::SIZE); // LEN
        assert_eq!(af[3], 1); // n_attacks
        // CRC covers CMD..payload.
        assert_eq!(*af.last().unwrap(), crc8_dvb_s2(&af[1..af.len() - 1]));
    }

    #[test]
    fn identity_parse_with_noise() {
        let frame = build_frame(TELEM_TYPE_IDENTITY, &[frame_type::CRSF]);
        let mut buf = vec![0x00, 0xFF, 0x7E, 0x99]; // leading noise
        buf.extend_from_slice(&frame);
        assert_eq!(parse_identity(&buf), Some(frame_type::CRSF));
        assert_eq!(parse_identity(&[0x00, 0x01, 0x02]), None);
    }

    /// Builds an event-payload header: stage + seq (u16 LE) + fw_ts_us (u32 LE).
    const TEST_EMIT_SEQ: u32 = 0xAABB_CCDD;
    fn event_header(stage: u8, seq: u16, fw_ts_us: u32) -> Vec<u8> {
        let mut h = vec![stage];
        h.extend_from_slice(&seq.to_le_bytes());
        h.extend_from_slice(&fw_ts_us.to_le_bytes());
        h.extend_from_slice(&TEST_EMIT_SEQ.to_le_bytes()); // emit_seq
        h
    }

    #[test]
    fn round_trip_crsf_flightmode() {
        // Fixed NUL-padded 16-byte field carrying "!FS!" (failsafe).
        let mut payload = event_header(0, 0, 0x1122_3344);
        let mut field = [0u8; CRSF_MODE_LEN];
        field[..4].copy_from_slice(b"!FS!");
        payload.extend_from_slice(&field);
        let frame = build_frame(TELEM_TYPE_CRSF_FLIGHTMODE, &payload);

        let mut dec = FrameDecoder::new();
        let events = dec.push(&frame, 42);
        assert_eq!(events.len(), 1);
        match &events[0] {
            InterceptorEvent::CrsfFlightMode {
                fw_timestamp_us,
                emit_seq,
                mode,
                timestamp,
            } => {
                assert_eq!(*fw_timestamp_us, 0x1122_3344);
                assert_eq!(*emit_seq, TEST_EMIT_SEQ);
                assert_eq!(mode, "!FS!");
                assert_eq!(*timestamp, 42);
            }
            other => panic!("wrong event: {other:?}"),
        }
    }

    #[test]
    fn round_trip_dshot() {
        let mut payload = event_header(STAGE_TAMPERED, 0x1234, 0x09AB_CDEF);
        payload.extend_from_slice(&[
            10u8, 0, // m1 = 10
            20, 0, // m2 = 20
            0, 8, // m3 = 2048
            250, 3, // m4 = 1018
        ]);
        let frame = build_frame(frame_type::DSHOT, &payload);
        let mut dec = FrameDecoder::new();
        let events = dec.push(&frame, 42);
        assert_eq!(events.len(), 1);
        match &events[0] {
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
            } => {
                assert_eq!(*stage, Stage::Tampered);
                assert_eq!(*seq, 0x1234);
                assert_eq!(*fw_timestamp_us, 0x09AB_CDEF);
                assert_eq!(*m1, 10.0);
                assert_eq!(*m2, 20.0);
                assert_eq!(*m3, 2048.0);
                assert_eq!(*m4, 1018.0);
                assert_eq!(*timestamp, 42);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn round_trip_dshot_frame() {
        let mut payload = event_header(STAGE_TAMPERED, 0x0102, 0x0003_0004);
        payload.push(2); // port = motor esc3
        payload.extend_from_slice(&1500u16.to_le_bytes()); // value
        let frame = build_frame(frame_type::DSHOT_FRAME, &payload);
        let mut dec = FrameDecoder::new();
        let events = dec.push(&frame, 99);
        assert_eq!(events.len(), 1);
        match &events[0] {
            InterceptorEvent::DShotFrame {
                stage,
                seq,
                fw_timestamp_us,
                emit_seq: _,
                port,
                value,
                timestamp,
            } => {
                assert_eq!(*stage, Stage::Tampered);
                assert_eq!(*seq, 0x0102);
                assert_eq!(*fw_timestamp_us, 0x0003_0004);
                assert_eq!(*port, 2);
                assert_eq!(*value, 1500);
                assert_eq!(*timestamp, 99);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn resync_after_leading_noise_and_bad_frame() {
        let mut good_payload = event_header(STAGE_RECEIVED, 7, 1000);
        good_payload.extend_from_slice(&[0x2C, 0x17, 0x64, 0, 0x1E, 0]);
        let good = build_frame(frame_type::IRC_TRAMP, &good_payload);
        let mut stream = vec![0x00, 0xFF, 0x7E, 0x99]; // noise + false sync + junk
        // A frame with a corrupted CRC (full CRSF payload = header + 16 × u16).
        let mut bad = build_frame(frame_type::CRSF, &[0u8; EVENT_HEADER_LEN + 32]);
        *bad.last_mut().unwrap() ^= 0xFF;
        stream.extend_from_slice(&bad);
        stream.extend_from_slice(&good);

        let mut dec = FrameDecoder::new();
        let events = dec.push(&stream, 7);
        assert_eq!(events.len(), 1, "only the valid Tramp frame should survive");
        match &events[0] {
            InterceptorEvent::IrcTramp {
                seq,
                frequency_mhz,
                power_mw,
                temperature_c,
                ..
            } => {
                assert_eq!(*seq, 7);
                assert_eq!(*frequency_mhz, 0x172C);
                assert_eq!(*power_mw, 0x0064);
                assert_eq!(*temperature_c, 0x001E);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn split_frame_across_pushes() {
        let mut payload = event_header(STAGE_RECEIVED, 0xABCD, 0x0001_0002);
        payload.extend_from_slice(&[3, 9, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        let frame = build_frame(frame_type::UBX, &payload);
        let (a, b) = frame.split_at(5);
        let mut dec = FrameDecoder::new();
        assert!(dec.push(a, 1).is_empty());
        let events = dec.push(b, 1);
        assert_eq!(events.len(), 1);
        match &events[0] {
            InterceptorEvent::Ubx {
                stage,
                seq,
                fw_timestamp_us,
                fix_type,
                num_sv,
                longitude,
                latitude,
                height_mm,
                ground_speed_mm_s,
                ..
            } => {
                assert_eq!(*stage, Stage::Received);
                assert_eq!(*seq, 0xABCD);
                assert_eq!(*fw_timestamp_us, 0x0001_0002);
                assert_eq!(*fix_type, 3);
                assert_eq!(*num_sv, 9);
                assert_eq!(*longitude, 1);
                assert_eq!(*latitude, 2);
                assert_eq!(*height_mm, 3);
                assert_eq!(*ground_speed_mm_s, 4);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
}
