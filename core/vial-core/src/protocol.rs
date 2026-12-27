//! Verified VIA and Vial raw-HID protocol constants and packet helpers.
//!
//! Important byte-order rule (matching `vial-kb/vial-gui`):
//! - Standard VIA fields (protocol version, keymap buffer offset, keycodes, layout options)
//!   are **big-endian**.
//! - Vial-specific metadata (keyboard ID, definition size, definition block index)
//!   is **little-endian**.
//! - Encoder keycodes returned by `CMD_VIAL_GET_ENCODER` are **big-endian**.

use crate::error::VialError;

/// Every VIA/Vial raw HID message is always 32 bytes long.
pub const MSG_LEN: usize = 32;

/// Maximum keymap or macro bytes transferred in a single packet.
pub const BUFFER_FETCH_CHUNK: usize = 28;

/// Standard QMK Raw HID USB usage page and usage ID.
pub const RAW_HID_USAGE_PAGE: u16 = 0xFF60;
pub const RAW_HID_USAGE: u16 = 0x61;

/// Magic text embedded in the USB serial number of genuine Vial keyboards.
pub const VIAL_SERIAL_NUMBER_MAGIC: &str = "vial:f64c2b3c";

/// Magic text embedded in the USB serial number of Vial bootloaders.
pub const VIBL_SERIAL_NUMBER_MAGIC: &str = "vibl:d4f8159c";

/// Safety cap on compressed definition download size (1 MiB).
pub const MAX_DEFINITION_BYTES: usize = 1_048_576;

/// Safety cap on decompressed definition JSON size (4 MiB) to guard against malformed payloads.
pub const MAX_DECOMPRESSED_DEFINITION_BYTES: usize = 4 * 1024 * 1024;

/// Safety cap on keymap buffer size (VIA buffer offset is a 16-bit integer).
pub const MAX_KEYMAP_BYTES: usize = u16::MAX as usize;

/// Safety cap on matrix dimensions so malformed definitions cannot allocate huge arrays.
pub const MAX_MATRIX_DIM: usize = 64;

/// Safety cap on layer count so malformed firmware replies cannot stall or exhaust memory.
pub const MAX_LAYERS: usize = 32;

// --- Standard VIA command bytes ---
pub const CMD_VIA_GET_PROTOCOL_VERSION: u8 = 0x01;
pub const CMD_VIA_GET_KEYBOARD_VALUE: u8 = 0x02;
pub const CMD_VIA_SET_KEYBOARD_VALUE: u8 = 0x03;
pub const CMD_VIA_GET_KEYCODE: u8 = 0x04;
pub const CMD_VIA_SET_KEYCODE: u8 = 0x05;
pub const CMD_VIA_GET_LAYER_COUNT: u8 = 0x11;
pub const CMD_VIA_KEYMAP_GET_BUFFER: u8 = 0x12;

/// Sub-command for `CMD_VIA_GET_KEYBOARD_VALUE` / `CMD_VIA_SET_KEYBOARD_VALUE`.
pub const VIA_LAYOUT_OPTIONS: u8 = 0x02;

// --- Vial prefix and sub-command bytes ---
pub const CMD_VIA_VIAL_PREFIX: u8 = 0xFE;
pub const CMD_VIAL_GET_KEYBOARD_ID: u8 = 0x00;
pub const CMD_VIAL_GET_SIZE: u8 = 0x01;
pub const CMD_VIAL_GET_DEFINITION: u8 = 0x02;
pub const CMD_VIAL_GET_ENCODER: u8 = 0x03;
pub const CMD_VIAL_GET_UNLOCK_STATUS: u8 = 0x05;

/// Number of unlock key slots included in the `CMD_VIAL_GET_UNLOCK_STATUS` reply.
pub const UNLOCK_KEY_SLOTS: usize = 15;

/// Creates a zero-padded 32-byte packet starting with `prefix`.
fn packet_with(prefix: &[u8]) -> [u8; MSG_LEN] {
    let mut pkt = [0u8; MSG_LEN];
    let len = prefix.len().min(MSG_LEN);
    pkt[..len].copy_from_slice(&prefix[..len]);
    pkt
}

pub fn build_via_get_protocol_version() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_GET_PROTOCOL_VERSION])
}

pub fn parse_via_protocol_version(resp: &[u8; MSG_LEN]) -> u16 {
    u16::from_be_bytes([resp[1], resp[2]])
}

pub fn build_vial_get_keyboard_id() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_KEYBOARD_ID])
}

/// Returns `(vial_protocol_version, keyboard_uid)`.
///
/// Note: Vial replies start right at byte 0 (no echoed `0xFE` prefix).
pub fn parse_vial_keyboard_id(resp: &[u8; MSG_LEN]) -> (u32, u64) {
    let vial_protocol = u32::from_le_bytes([resp[0], resp[1], resp[2], resp[3]]);
    let keyboard_uid = u64::from_le_bytes([
        resp[4], resp[5], resp[6], resp[7], resp[8], resp[9], resp[10], resp[11],
    ]);
    (vial_protocol, keyboard_uid)
}

pub fn build_vial_get_size() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_SIZE])
}

pub fn parse_vial_size(resp: &[u8; MSG_LEN]) -> u32 {
    u32::from_le_bytes([resp[0], resp[1], resp[2], resp[3]])
}

pub fn build_vial_get_definition(block: u32) -> [u8; MSG_LEN] {
    let b = block.to_le_bytes();
    packet_with(&[
        CMD_VIA_VIAL_PREFIX,
        CMD_VIAL_GET_DEFINITION,
        b[0],
        b[1],
        b[2],
        b[3],
    ])
}

pub fn build_via_get_layer_count() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_GET_LAYER_COUNT])
}

pub fn parse_via_layer_count(resp: &[u8; MSG_LEN]) -> u8 {
    resp[1]
}

pub fn build_via_keymap_get_buffer(offset: u16, size: u8) -> [u8; MSG_LEN] {
    let off = offset.to_be_bytes();
    packet_with(&[CMD_VIA_KEYMAP_GET_BUFFER, off[0], off[1], size])
}

pub fn parse_via_keymap_chunk(resp: &[u8; MSG_LEN], size: usize) -> Result<&[u8], VialError> {
    if size > BUFFER_FETCH_CHUNK || 4 + size > MSG_LEN {
        return Err(VialError::Protocol(format!(
            "Invalid keymap chunk size requested: {size}"
        )));
    }
    Ok(&resp[4..4 + size])
}

pub fn build_vial_get_encoder(layer: u8, index: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_ENCODER, layer, index])
}

/// Returns `(clockwise_keycode, counter_clockwise_keycode)` (big-endian).
pub fn parse_vial_encoder(resp: &[u8; MSG_LEN]) -> (u16, u16) {
    let cw = u16::from_be_bytes([resp[0], resp[1]]);
    let ccw = u16::from_be_bytes([resp[2], resp[3]]);
    (cw, ccw)
}

pub fn build_vial_get_unlock_status() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_UNLOCK_STATUS])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlockStatus {
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub unlock_keys: Vec<(u8, u8)>,
}

pub fn parse_vial_unlock_status(resp: &[u8; MSG_LEN]) -> UnlockStatus {
    let unlocked = resp[0] != 0;
    let unlock_in_progress = resp[1] != 0;
    let mut unlock_keys = Vec::new();
    for i in 0..UNLOCK_KEY_SLOTS {
        let row = resp[2 + i * 2];
        let col = resp[3 + i * 2];
        if row != 0xFF && col != 0xFF {
            unlock_keys.push((row, col));
        }
    }
    UnlockStatus {
        unlocked,
        unlock_in_progress,
        unlock_keys,
    }
}

pub fn build_via_get_layout_options() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_GET_KEYBOARD_VALUE, VIA_LAYOUT_OPTIONS])
}

pub fn parse_via_layout_options(resp: &[u8; MSG_LEN]) -> u32 {
    u32::from_be_bytes([resp[2], resp[3], resp[4], resp[5]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn via_protocol_version_is_big_endian() {
        let mut resp = [0u8; MSG_LEN];
        resp[0] = CMD_VIA_GET_PROTOCOL_VERSION;
        resp[1] = 0x00;
        resp[2] = 0x09;
        assert_eq!(parse_via_protocol_version(&resp), 9);
    }

    #[test]
    fn vial_keyboard_id_is_little_endian_from_byte_zero() {
        let mut resp = [0u8; MSG_LEN];
        resp[0..4].copy_from_slice(&6u32.to_le_bytes());
        resp[4..12].copy_from_slice(&0x0102_0304_0506_0708u64.to_le_bytes());
        let (proto, uid) = parse_vial_keyboard_id(&resp);
        assert_eq!(proto, 6);
        assert_eq!(uid, 0x0102_0304_0506_0708);
    }

    #[test]
    fn vial_size_and_definition_block_are_little_endian() {
        let pkt = build_vial_get_definition(0x0102_0304);
        assert_eq!(&pkt[0..6], &[0xFE, 0x02, 0x04, 0x03, 0x02, 0x01]);

        let mut resp = [0u8; MSG_LEN];
        resp[0..4].copy_from_slice(&1234u32.to_le_bytes());
        assert_eq!(parse_vial_size(&resp), 1234);
    }

    #[test]
    fn keymap_buffer_offset_is_big_endian() {
        let pkt = build_via_keymap_get_buffer(0x0120, 28);
        assert_eq!(&pkt[0..4], &[0x12, 0x01, 0x20, 28]);

        let mut resp = [0u8; MSG_LEN];
        resp[4] = 0x00;
        resp[5] = 0x04; // KC_A
        let chunk = parse_via_keymap_chunk(&resp, 2).expect("valid chunk");
        assert_eq!(chunk, &[0x00, 0x04]);
        assert!(parse_via_keymap_chunk(&resp, 30).is_err());
    }

    #[test]
    fn encoder_keycodes_are_big_endian() {
        let mut resp = [0u8; MSG_LEN];
        resp[0..2].copy_from_slice(&0x0080u16.to_be_bytes());
        resp[2..4].copy_from_slice(&0x0081u16.to_be_bytes());
        assert_eq!(parse_vial_encoder(&resp), (0x0080, 0x0081));
    }

    #[test]
    fn unlock_status_skips_ff_slots() {
        let mut resp = [0xFFu8; MSG_LEN];
        resp[0] = 0; // locked
        resp[1] = 1; // in progress
        resp[2] = 0;
        resp[3] = 0;
        resp[4] = 0;
        resp[5] = 1;
        let status = parse_vial_unlock_status(&resp);
        assert!(!status.unlocked);
        assert!(status.unlock_in_progress);
        assert_eq!(status.unlock_keys, vec![(0, 0), (0, 1)]);
    }

    #[test]
    fn layout_options_is_big_endian() {
        let mut resp = [0u8; MSG_LEN];
        resp[2..6].copy_from_slice(&0x0000_0005u32.to_be_bytes());
        assert_eq!(parse_via_layout_options(&resp), 5);
    }
}
