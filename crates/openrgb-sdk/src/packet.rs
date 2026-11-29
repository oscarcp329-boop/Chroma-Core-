//! Packet identifiers and the 16 byte header.

pub const MAGIC: [u8; 4] = *b"ORGB";
pub const HEADER_LEN: usize = 16;
/// Refuse absurd payloads instead of allocating unbounded memory.
pub const MAX_PAYLOAD: u32 = 64 * 1024 * 1024;

pub mod id {
    pub const REQUEST_CONTROLLER_COUNT: u32 = 0;
    pub const REQUEST_CONTROLLER_DATA: u32 = 1;
    pub const REQUEST_PROTOCOL_VERSION: u32 = 40;
    pub const SET_CLIENT_NAME: u32 = 50;
    pub const DEVICE_LIST_UPDATED: u32 = 100;
    pub const REQUEST_RESCAN_DEVICES: u32 = 140;
    pub const PROFILE_LIST: u32 = 150;
    pub const PROFILE_SAVE: u32 = 151;
    pub const PROFILE_LOAD: u32 = 152;
    pub const PROFILE_DELETE: u32 = 153;
    pub const PLUGIN_LIST: u32 = 200;
    pub const RESIZE_ZONE: u32 = 1000;
    pub const UPDATE_LEDS: u32 = 1050;
    pub const UPDATE_ZONE_LEDS: u32 = 1051;
    pub const UPDATE_SINGLE_LED: u32 = 1052;
    pub const SET_CUSTOM_MODE: u32 = 1100;
    pub const UPDATE_MODE: u32 = 1101;
    pub const SAVE_MODE: u32 = 1102;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub device: u32,
    pub id: u32,
    pub size: u32,
}

impl Header {
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[0..4].copy_from_slice(&MAGIC);
        b[4..8].copy_from_slice(&self.device.to_le_bytes());
        b[8..12].copy_from_slice(&self.id.to_le_bytes());
        b[12..16].copy_from_slice(&self.size.to_le_bytes());
        b
    }

    pub fn decode(b: &[u8; HEADER_LEN]) -> crate::Result<Self> {
        if b[0..4] != MAGIC {
            return Err(crate::Error::Protocol("bad packet magic".into()));
        }
        let u = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let h = Header { device: u(4), id: u(8), size: u(12) };
        if h.size > MAX_PAYLOAD {
            return Err(crate::Error::Protocol(format!("payload of {} bytes exceeds limit", h.size)));
        }
        Ok(h)
    }
}

/// Builds a full packet (header + payload).
pub fn build(device: u32, id: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&Header { device, id, size: payload.len() as u32 }.encode());
    out.extend_from_slice(payload);
    out
}
