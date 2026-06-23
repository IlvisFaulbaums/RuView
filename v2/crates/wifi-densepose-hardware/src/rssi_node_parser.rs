//! RSSI-only observer packet parser for ESP8266MOD-class nodes.
//!
//! ESP8266 hardware does not expose CSI. This parser intentionally models the
//! node as a low-fidelity RSSI observer so host code can route its telemetry
//! without pretending it is an ADR-018 CSI source.

use crate::error::ParseError;
use serde::{Deserialize, Serialize};

/// RuView RSSI observer packet magic (ESP8266MOD limited sensor path).
pub const RUVIEW_RSSI_NODE_MAGIC: u32 = 0xC5110008;
/// Current RSSI observer wire-format version.
pub const RSSI_NODE_PACKET_VERSION: u8 = 1;
/// Fixed RSSI observer packet size in bytes.
pub const RSSI_NODE_PACKET_SIZE: usize = 28;

/// The ESP8266 node is associated to an AP and `rssi_dbm` is meaningful.
pub const RSSI_NODE_FLAG_CONNECTED: u16 = 1 << 0;
/// The BSSID field contains a non-zero AP MAC address.
pub const RSSI_NODE_FLAG_BSSID_VALID: u16 = 1 << 1;

/// Parsed ESP8266MOD RSSI observer packet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RssiNodePacket {
    pub node_id: u8,
    pub flags: u16,
    pub sequence: u32,
    pub timestamp_ms: u32,
    /// 2.4 GHz WiFi channel, or 0 when unknown/disconnected.
    pub channel: u8,
    /// Associated-AP RSSI in dBm. `-127` is the firmware's unknown sentinel.
    pub rssi_dbm: i8,
    /// Noise floor in dBm. `-127` means the ESP8266 firmware cannot report it.
    pub noise_floor_dbm: i8,
    pub bssid: [u8; 6],
}

impl RssiNodePacket {
    pub fn is_connected(&self) -> bool {
        (self.flags & RSSI_NODE_FLAG_CONNECTED) != 0
    }

    pub fn has_bssid(&self) -> bool {
        (self.flags & RSSI_NODE_FLAG_BSSID_VALID) != 0 && self.bssid != [0; 6]
    }

    pub fn bssid_string(&self) -> Option<String> {
        if !self.has_bssid() {
            return None;
        }

        Some(format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.bssid[0],
            self.bssid[1],
            self.bssid[2],
            self.bssid[3],
            self.bssid[4],
            self.bssid[5],
        ))
    }

    /// Encode using the fixed little-endian wire layout shared with firmware.
    pub fn to_bytes(&self) -> [u8; RSSI_NODE_PACKET_SIZE] {
        let mut out = [0u8; RSSI_NODE_PACKET_SIZE];
        out[0..4].copy_from_slice(&RUVIEW_RSSI_NODE_MAGIC.to_le_bytes());
        out[4] = RSSI_NODE_PACKET_VERSION;
        out[5] = self.node_id;
        out[6..8].copy_from_slice(&self.flags.to_le_bytes());
        out[8..12].copy_from_slice(&self.sequence.to_le_bytes());
        out[12..16].copy_from_slice(&self.timestamp_ms.to_le_bytes());
        out[16] = self.channel;
        out[17] = self.rssi_dbm as u8;
        out[18] = self.noise_floor_dbm as u8;
        out[19] = 0;
        out[20..26].copy_from_slice(&self.bssid);
        // bytes 26..28 are reserved for a future checksum/version extension.
        out
    }
}

/// Parser for fixed-size ESP8266MOD RSSI observer packets.
pub struct RssiNodeParser;

impl RssiNodeParser {
    pub fn parse_packet(data: &[u8]) -> Result<(RssiNodePacket, usize), ParseError> {
        if data.len() < RSSI_NODE_PACKET_SIZE {
            return Err(ParseError::InsufficientData {
                needed: RSSI_NODE_PACKET_SIZE,
                got: data.len(),
            });
        }

        let magic = u32::from_le_bytes(data[0..4].try_into().unwrap());
        if magic != RUVIEW_RSSI_NODE_MAGIC {
            return Err(ParseError::InvalidMagic {
                expected: RUVIEW_RSSI_NODE_MAGIC,
                got: magic,
            });
        }

        let version = data[4];
        if version != RSSI_NODE_PACKET_VERSION {
            return Err(ParseError::ByteError {
                offset: 4,
                message: format!(
                    "Unsupported RSSI node packet version {version}; expected {RSSI_NODE_PACKET_VERSION}"
                ),
            });
        }

        let channel = data[16];
        if channel > 14 {
            return Err(ParseError::ByteError {
                offset: 16,
                message: format!("Invalid ESP8266 2.4 GHz channel {channel}"),
            });
        }

        let rssi_dbm = data[17] as i8;
        if rssi_dbm > 0 {
            return Err(ParseError::InvalidRssi {
                value: rssi_dbm as i32,
            });
        }

        let noise_floor_dbm = data[18] as i8;
        if noise_floor_dbm > 0 {
            return Err(ParseError::ByteError {
                offset: 18,
                message: format!("Invalid noise floor {noise_floor_dbm} dBm"),
            });
        }

        let mut bssid = [0u8; 6];
        bssid.copy_from_slice(&data[20..26]);

        Ok((
            RssiNodePacket {
                node_id: data[5],
                flags: u16::from_le_bytes(data[6..8].try_into().unwrap()),
                sequence: u32::from_le_bytes(data[8..12].try_into().unwrap()),
                timestamp_ms: u32::from_le_bytes(data[12..16].try_into().unwrap()),
                channel,
                rssi_dbm,
                noise_floor_dbm,
                bssid,
            },
            RSSI_NODE_PACKET_SIZE,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_packet() -> RssiNodePacket {
        RssiNodePacket {
            node_id: 86,
            flags: RSSI_NODE_FLAG_CONNECTED | RSSI_NODE_FLAG_BSSID_VALID,
            sequence: 42,
            timestamp_ms: 12_345,
            channel: 6,
            rssi_dbm: -58,
            noise_floor_dbm: -127,
            bssid: [0x24, 0xA4, 0x3C, 0x01, 0x02, 0x03],
        }
    }

    #[test]
    fn parses_valid_rssi_observer_packet() {
        let wire = sample_packet().to_bytes();
        let (pkt, consumed) = RssiNodeParser::parse_packet(&wire).unwrap();
        assert_eq!(consumed, RSSI_NODE_PACKET_SIZE);
        assert_eq!(pkt.node_id, 86);
        assert_eq!(pkt.sequence, 42);
        assert_eq!(pkt.channel, 6);
        assert_eq!(pkt.rssi_dbm, -58);
        assert!(pkt.is_connected());
        assert_eq!(pkt.bssid_string().as_deref(), Some("24:A4:3C:01:02:03"));
    }

    #[test]
    fn round_trips_wire_bytes() {
        let pkt = sample_packet();
        let wire = pkt.to_bytes();
        let (decoded, _) = RssiNodeParser::parse_packet(&wire).unwrap();
        assert_eq!(decoded, pkt);
    }

    #[test]
    fn rejects_wrong_magic() {
        let mut wire = sample_packet().to_bytes();
        wire[0..4].copy_from_slice(&0xC5110001u32.to_le_bytes());
        assert!(matches!(
            RssiNodeParser::parse_packet(&wire),
            Err(ParseError::InvalidMagic { .. })
        ));
    }

    #[test]
    fn rejects_invalid_positive_rssi() {
        let mut wire = sample_packet().to_bytes();
        wire[17] = 12;
        assert!(matches!(
            RssiNodeParser::parse_packet(&wire),
            Err(ParseError::InvalidRssi { value: 12 })
        ));
    }
}
