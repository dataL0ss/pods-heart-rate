//! AirPods Pro 3 in-ear optical heart-rate packets over the AAP sensor opcode (`0x0017`).
//!
//! Verified on AirPods Pro 3 (`A3063`/`A3064`, firmware `242F`, service ID `0x14`)
//! and earlier AirPods Pro 3 firmware (service ID `0x13`).

use crate::packet::ACCESSORY_HEADER;

/// Opcode for `RTBuddy` sensor commands, acknowledgements, and reports on `CONTROL_PSM`.
pub const OPCODE: u16 = 0x0017;

/// Incoming L2CAP MTU needed so sensor descriptors and reports are not truncated.
pub const SENSOR_IMTU: u16 = 2048;

/// `IOKit` `kIOReturnBadArgument`, returned when a firmware expects the other heart-rate service ID.
pub const ERROR_BAD_ARGUMENT: u32 = 0xE000_02C2;

/// Report `flags` value once the PPG optical sensor has locked onto a valid pulse.
pub const LOCKED_FLAGS: u32 = 0x0000_1000;

/// Length of the fixed sensor header preceding the protobuf body in a `0x0017` SDU.
const SENSOR_HEADER_LEN: usize = 12;
/// Exact byte length of a canonical heart-rate report payload after the marker.
const REPORT_LEN: usize = 18;
/// Report type byte at offset 0 of a canonical heart-rate report.
const REPORT_ID: u8 = 0x01;
/// Wire values for the earbud side field inside a heart-rate report.
const SIDE_LEFT: u8 = 1;
const SIDE_RIGHT: u8 = 2;
/// Protobuf field tags inside a `0x0017` service acknowledgement.
const ACK_FIELD_TAG: u8 = 0x4a;
const SERVICE_FIELD_TAG: u8 = 0x08;
const ERROR_FIELD_TAG: u8 = 0x10;
/// Length of the field tag and one-byte length prefix preceding an ack submessage.
const ACK_PREFIX_LEN: usize = 2;
/// Bounds and bit masks for unsigned LEB128 varints (at most 10 bytes for 64 bits).
const VARINT_MAX_BYTES: usize = 10;
const VARINT_CONTINUE_BIT: u8 = 0x80;
const VARINT_VALUE_MASK: u8 = 0x7f;
const VARINT_SHIFT_STEP: u32 = 7;
const BITS_IN_U64: u32 = 64;
/// Marker preceding an 18-byte heart-rate report on service `0x14` (firmware `242F`).
const MARKER_V2: [u8; 6] = [0x3a, 0x16, 0x08, 0x14, 0x1a, 0x12];
/// Marker preceding an 18-byte heart-rate report on service `0x13` (older AirPods Pro 3 firmware).
const MARKER_V1: [u8; 6] = [0x3a, 0x16, 0x08, 0x13, 0x1a, 0x12];

/// Enables the hardware heart-rate setting (`0x30 = 1`).
pub const HEART_RATE_ON: [u8; 11] = [
    0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x30, 0x01, 0x00, 0x00, 0x00,
];

/// Disables the hardware heart-rate setting (`0x30 = 0`) to power down the PPG LED.
pub const HEART_RATE_OFF: [u8; 11] = [
    0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x30, 0x00, 0x00, 0x00, 0x00,
];

/// Starts 1 Hz heart-rate streaming (`1_000_000 us = 0x000f4240`) on service `0x14`.
const START_HEART_RATE_V2: [u8; 28] = [
    0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x10, 0x00, 0x08, 0xa7, 0x02, 0x42,
    0x0b, 0x08, 0x14, 0x10, 0x02, 0x1a, 0x05, 0x01, 0x40, 0x42, 0x0f, 0x00,
];

/// Stops heart-rate streaming on service `0x14`.
const STOP_HEART_RATE_V2: [u8; 28] = [
    0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x10, 0x00, 0x08, 0xb1, 0x02, 0x42,
    0x0b, 0x08, 0x14, 0x10, 0x02, 0x1a, 0x05, 0x01, 0x00, 0x00, 0x00, 0x00,
];

/// Starts 1 Hz heart-rate streaming on service `0x13` (older AirPods Pro 3 firmware).
const START_HEART_RATE_V1: [u8; 28] = [
    0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x10, 0x00, 0x08, 0xe3, 0x46, 0x42,
    0x0b, 0x08, 0x13, 0x10, 0x02, 0x1a, 0x05, 0x01, 0x40, 0x42, 0x0f, 0x00,
];

/// Stops heart-rate streaming on service `0x13`.
const STOP_HEART_RATE_V1: [u8; 28] = [
    0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x10, 0x00, 0x08, 0xe2, 0x46, 0x42,
    0x0b, 0x08, 0x13, 0x10, 0x02, 0x1a, 0x05, 0x01, 0x00, 0x00, 0x00, 0x00,
];

/// `RTBuddy` service ID carrying AirPods Pro 3 heart-rate reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeartRateService {
    /// Service ID `0x14` (20) on firmware `242F` (`91.34...`).
    V2,
    /// Service ID `0x13` (19) on earlier AirPods Pro 3 firmware.
    V1,
}

impl HeartRateService {
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Self::V2 => 0x14,
            Self::V1 => 0x13,
        }
    }

    #[must_use]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0x14 => Some(Self::V2),
            0x13 => Some(Self::V1),
            _ => None,
        }
    }

    #[must_use]
    pub const fn start_packet(self) -> &'static [u8] {
        match self {
            Self::V2 => &START_HEART_RATE_V2,
            Self::V1 => &START_HEART_RATE_V1,
        }
    }

    #[must_use]
    pub const fn stop_packet(self) -> &'static [u8] {
        match self {
            Self::V2 => &STOP_HEART_RATE_V2,
            Self::V1 => &STOP_HEART_RATE_V1,
        }
    }
}

/// Which earbud produced the heart-rate sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeartRateSide {
    Left,
    Right,
}

impl HeartRateSide {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    const fn from_wire(value: u8) -> Option<Self> {
        match value {
            SIDE_LEFT => Some(Self::Left),
            SIDE_RIGHT => Some(Self::Right),
            _ => None,
        }
    }
}

/// One decoded 18-byte AirPods Pro 3 heart-rate report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartRateReport {
    pub service: HeartRateService,
    pub bpm: u8,
    pub confidence: u8,
    pub sequence: u16,
    pub side: Option<HeartRateSide>,
    pub timestamp_ticks: u64,
    pub flags: u32,
}

impl HeartRateReport {
    /// True once the optical PPG sensor has locked onto a valid pulse (past warmup).
    #[must_use]
    pub const fn is_locked(self) -> bool {
        self.flags == LOCKED_FLAGS && self.bpm > 0
    }
}

/// Acknowledgement or error reply for a `0x0017` sensor command (`field 9 = 0x4a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceAck {
    pub service: HeartRateService,
    pub error: Option<u32>,
}

/// A heart-rate-relevant packet carried inside opcode `0x0017`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartRatePacket {
    Report(HeartRateReport),
    Ack(ServiceAck),
}

/// Parses one `0x0017` sensor SDU into a heart-rate report or service acknowledgement, if present.
// Sample input: `04 00 04 00 17 00 00 00 10 00 1d 00 08 92 64 10 01 3a 16 08 14 1a 12 01 48 ee 32 00 02 40 ba 68 75 c7 19 00 00 00 10 00 00`.
#[must_use]
pub fn parse(sdu: &[u8]) -> Option<HeartRatePacket> {
    if !is_sensor_sdu(sdu) {
        return None;
    }
    if let Some(report) = parse_report(sdu) {
        return Some(HeartRatePacket::Report(report));
    }
    parse_ack(sdu).map(HeartRatePacket::Ack)
}

fn is_sensor_sdu(sdu: &[u8]) -> bool {
    let Some(after_header) = sdu.strip_prefix(&ACCESSORY_HEADER) else {
        return false;
    };
    let Some(opcode) = after_header.first_chunk::<2>() else {
        return false;
    };
    u16::from_le_bytes(*opcode) == OPCODE
}

// Sample input: `04 00 04 00 17 00 00 00 10 00 1d 00 08 92 64 10 01 3a 16 08 14 1a 12 01 48 ee 32 00 02 40 ba 68 75 c7 19 00 00 00 10 00 00`.
fn parse_report(sdu: &[u8]) -> Option<HeartRateReport> {
    let (service, payload) = find_marker(sdu, MARKER_V2, HeartRateService::V2)
        .or_else(|| find_marker(sdu, MARKER_V1, HeartRateService::V1))?;
    let raw = payload.first_chunk::<REPORT_LEN>()?;
    if raw[0] != REPORT_ID {
        return None;
    }
    let bpm = raw[1];
    let confidence = raw[2];
    let sequence = u16::from_le_bytes([raw[3], raw[4]]);
    let side = HeartRateSide::from_wire(raw[5]);
    let timestamp_ticks = u64::from_le_bytes([
        raw[6], raw[7], raw[8], raw[9], raw[10], raw[11], raw[12], raw[13],
    ]);
    let flags = u32::from_le_bytes([raw[14], raw[15], raw[16], raw[17]]);
    Some(HeartRateReport {
        service,
        bpm,
        confidence,
        sequence,
        side,
        timestamp_ticks,
        flags,
    })
}

fn find_marker(
    sdu: &[u8],
    marker: [u8; 6],
    service: HeartRateService,
) -> Option<(HeartRateService, &[u8])> {
    let offset = sdu
        .windows(marker.len())
        .position(|window| window == marker)?;
    let start = offset.checked_add(marker.len())?;
    let tail = sdu.get(start..)?;
    Some((service, tail))
}

// Sample input: `04 00 04 00 17 00 00 00 10 00 0e 00 08 10 10 01 4a 08 08 13 10 c2 85 80 80 0e`.
fn parse_ack(sdu: &[u8]) -> Option<ServiceAck> {
    let body = sdu.get(SENSOR_HEADER_LEN..)?;
    let mut index = 0usize;
    while let Some(slice) = body.get(index..) {
        let Some(&tag) = slice.first() else {
            break;
        };
        if tag == ACK_FIELD_TAG
            && let Some(&submessage_len_byte) = slice.get(1)
        {
            let submessage_len = usize::from(submessage_len_byte);
            let submessage_end = ACK_PREFIX_LEN.checked_add(submessage_len)?;
            if let Some(submessage) = slice.get(ACK_PREFIX_LEN..submessage_end)
                && let Some(ack) = parse_ack_submessage(submessage)
            {
                return Some(ack);
            }
        }
        index = index.checked_add(1)?;
    }
    None
}

// Sample input: `08 13 10 c2 85 80 80 0e` (service 0x13 with error 0xe00002c2) or `08 14` (service 0x14 ok).
fn parse_ack_submessage(submessage: &[u8]) -> Option<ServiceAck> {
    let &[SERVICE_FIELD_TAG, service_byte, ref rest @ ..] = submessage else {
        return None;
    };
    let service = HeartRateService::from_id(service_byte)?;
    if rest.is_empty() {
        return Some(ServiceAck {
            service,
            error: None,
        });
    }
    let &[ERROR_FIELD_TAG, ref varint_bytes @ ..] = rest else {
        return None;
    };
    let error = decode_varint_u32(varint_bytes)?;
    Some(ServiceAck {
        service,
        error: Some(error),
    })
}

// Sample input: `c2 85 80 80 0e` -> `Some(0xe000_02c2)` (`kIOReturnBadArgument`).
fn decode_varint_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > VARINT_MAX_BYTES {
        return None;
    }
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        let low = u64::from(byte & VARINT_VALUE_MASK);
        if shift < BITS_IN_U64 {
            value |= low.wrapping_shl(shift);
        }
        if byte & VARINT_CONTINUE_BIT == 0 {
            let consumed = index.checked_add(1)?;
            if consumed != bytes.len() {
                return None;
            }
            // Apple IOReturn codes are 32-bit values encoded as unsigned varints.
            return u32::try_from(value & u64::from(u32::MAX)).ok();
        }
        shift = shift.checked_add(VARINT_SHIFT_STEP)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::fixture::hex;

    const FUZZ_INPUT_MAX: usize = 512;

    #[test]
    fn parses_real_firmware_242f_locked_report() {
        let sdu = hex("04 00 04 00 17 00 00 00 10 00 1d 00 08 92 64 10 01 \
             3a 16 08 14 1a 12 01 48 ee 32 00 02 40 ba 68 75 c7 19 00 00 00 10 00 00");
        let Some(HeartRatePacket::Report(report)) = parse(&sdu) else {
            panic!("expected heart-rate report");
        };
        assert_eq!(report.service, HeartRateService::V2);
        assert_eq!(report.bpm, 72);
        assert_eq!(report.confidence, 0xee);
        assert_eq!(report.sequence, 0x0032);
        assert_eq!(report.side, Some(HeartRateSide::Right));
        assert_eq!(report.flags, LOCKED_FLAGS);
        assert!(report.is_locked());
    }

    #[test]
    fn marks_warmup_report_as_not_locked() {
        let sdu = hex("04 00 04 00 17 00 00 00 10 00 1d 00 08 9b 49 10 01 \
             3a 16 08 14 1a 12 01 a9 14 00 00 02 10 c5 2e d1 bb 19 00 00 01 10 82 81");
        let Some(HeartRatePacket::Report(report)) = parse(&sdu) else {
            panic!("expected warmup report");
        };
        assert_eq!(report.bpm, 169);
        assert_eq!(report.confidence, 20);
        assert!(!report.is_locked());
    }

    #[test]
    fn parses_v1_service_13_report() {
        let sdu = hex("04 00 04 00 17 00 00 00 10 00 1d 00 08 01 01 10 01 \
             3a 16 08 13 1a 12 01 44 d2 07 00 01 10 00 00 00 00 00 00 00 00 10 00 00");
        let Some(HeartRatePacket::Report(report)) = parse(&sdu) else {
            panic!("expected v1 report");
        };
        assert_eq!(report.service, HeartRateService::V1);
        assert_eq!(report.bpm, 68);
        assert_eq!(report.side, Some(HeartRateSide::Left));
        assert!(report.is_locked());
    }

    #[test]
    fn parses_clean_ack_and_bad_argument_ack() {
        let ok_ack = hex("04 00 04 00 17 00 00 00 10 00 09 00 08 9b 26 10 01 4a 02 08 14");
        assert_eq!(
            parse(&ok_ack),
            Some(HeartRatePacket::Ack(ServiceAck {
                service: HeartRateService::V2,
                error: None,
            }))
        );

        let err_ack =
            hex("04 00 04 00 17 00 00 00 10 00 0e 00 08 10 10 01 4a 08 08 13 10 c2 85 80 80 0e");
        assert_eq!(
            parse(&err_ack),
            Some(HeartRatePacket::Ack(ServiceAck {
                service: HeartRateService::V1,
                error: Some(ERROR_BAD_ARGUMENT),
            }))
        );
    }

    #[test]
    fn ignores_non_heart_rate_service_acks() {
        let head_ack = hex("04 00 04 00 17 00 00 00 10 00 08 00 08 0f 10 01 4a 02 08 0e");
        assert_eq!(parse(&head_ack), None);
    }

    proptest! {
        #[test]
        fn parser_never_panics_on_arbitrary_bytes(
            bytes in proptest::collection::vec(any::<u8>(), 0..FUZZ_INPUT_MAX),
        ) {
            let _packet = parse(&bytes);
        }
    }
}
