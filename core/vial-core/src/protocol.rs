//! Verified VIA and Vial raw-HID protocol constants and packet helpers.
//!
//! Important byte-order rule (matching `vial-kb/vial-gui`):
//! - Standard VIA fields (protocol version, keymap buffer offset, keycodes, layout options)
//!   are **big-endian**.
//! - Vial-specific metadata (keyboard ID, definition size, definition block index)
//!   is **little-endian**.
//! - Encoder keycodes returned by `CMD_VIAL_GET_ENCODER` are **big-endian**.

use serde::{Deserialize, Serialize};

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

/// Safety cap on `.vil` backup files (2 MiB).
pub const MAX_VIL_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Safety cap on macro buffer size (VIA macro buffer offset is a 16-bit integer).
pub const MAX_MACRO_BUFFER_BYTES: usize = u16::MAX as usize;

/// Vial protocol thresholds used by macros, dynamic entries, QMK settings, and keycodes.
pub const VIAL_PROTOCOL_ADVANCED_MACROS: u32 = 2;
pub const VIAL_PROTOCOL_DYNAMIC: u32 = 4;
pub const VIAL_PROTOCOL_QMK_SETTINGS: u32 = 4;
pub const VIAL_PROTOCOL_EXT_MACROS: u32 = 5;
pub const VIAL_PROTOCOL_KEY_OVERRIDE: u32 = 5;
pub const VIAL_PROTOCOL_KEYCODES_V6: u32 = 6;

/// QMK / Vial macro bytecode prefix and action opcodes.
pub const SS_QMK_PREFIX: u8 = 0x01;
pub const SS_TAP_CODE: u8 = 0x01;
pub const SS_DOWN_CODE: u8 = 0x02;
pub const SS_UP_CODE: u8 = 0x03;
pub const SS_DELAY_CODE: u8 = 0x04;
pub const VIAL_MACRO_EXT_TAP: u8 = 0x05;
pub const VIAL_MACRO_EXT_DOWN: u8 = 0x06;
pub const VIAL_MACRO_EXT_UP: u8 = 0x07;

// --- Standard VIA command bytes ---
pub const CMD_VIA_GET_PROTOCOL_VERSION: u8 = 0x01;
pub const CMD_VIA_GET_KEYBOARD_VALUE: u8 = 0x02;
pub const CMD_VIA_SET_KEYBOARD_VALUE: u8 = 0x03;
pub const CMD_VIA_GET_KEYCODE: u8 = 0x04;
pub const CMD_VIA_SET_KEYCODE: u8 = 0x05;
pub const CMD_VIA_LIGHTING_SET_VALUE: u8 = 0x07;
pub const CMD_VIA_LIGHTING_GET_VALUE: u8 = 0x08;
pub const CMD_VIA_LIGHTING_SAVE: u8 = 0x09;
pub const CMD_VIA_MACRO_GET_COUNT: u8 = 0x0C;

// --- Lighting sub-commands ---
pub const QMK_BACKLIGHT_BRIGHTNESS: u8 = 0x09;
pub const QMK_BACKLIGHT_EFFECT: u8 = 0x0A;
pub const QMK_RGBLIGHT_BRIGHTNESS: u8 = 0x80;
pub const QMK_RGBLIGHT_EFFECT: u8 = 0x81;
pub const QMK_RGBLIGHT_EFFECT_SPEED: u8 = 0x82;
pub const QMK_RGBLIGHT_COLOR: u8 = 0x83;
pub const VIALRGB_GET_INFO: u8 = 0x40;
pub const VIALRGB_GET_MODE: u8 = 0x41;
pub const VIALRGB_GET_SUPPORTED: u8 = 0x42;
pub const VIALRGB_SET_MODE: u8 = 0x41;
pub const CMD_VIA_MACRO_GET_BUFFER_SIZE: u8 = 0x0D;
pub const CMD_VIA_MACRO_GET_BUFFER: u8 = 0x0E;
pub const CMD_VIA_MACRO_SET_BUFFER: u8 = 0x0F;
pub const CMD_VIA_GET_LAYER_COUNT: u8 = 0x11;
pub const CMD_VIA_KEYMAP_GET_BUFFER: u8 = 0x12;

/// Sub-command for `CMD_VIA_GET_KEYBOARD_VALUE` / `CMD_VIA_SET_KEYBOARD_VALUE`.
pub const VIA_LAYOUT_OPTIONS: u8 = 0x02;
/// Sub-command for `CMD_VIA_GET_KEYBOARD_VALUE` to read live pressed switch matrix bits.
pub const VIA_SWITCH_MATRIX_STATE: u8 = 0x03;

/// Firmware reply byte indicating an unsupported/unhandled VIA command.
pub const CMD_VIA_UNHANDLED: u8 = 0xFF;

/// Verifies that a standard VIA reply (commands `0x01..=0x12`) echoed the expected command byte
/// and was not rejected with `0xFF` (`id_unhandled`).
///
/// Do **not** call this on Vial `0xFE` sub-command replies — Vial replies begin at byte 0 with
/// payload data and do not echo `0xFE`.
pub fn check_via_reply(resp: &[u8; MSG_LEN], expected_cmd: u8) -> Result<(), VialError> {
    if resp[0] == CMD_VIA_UNHANDLED {
        return Err(VialError::Unsupported(format!(
            "Keyboard does not support VIA command 0x{expected_cmd:02X}"
        )));
    }
    if resp[0] != expected_cmd {
        return Err(VialError::Protocol(format!(
            "Unexpected VIA reply byte 0x{:02X} (expected 0x{expected_cmd:02X})",
            resp[0]
        )));
    }
    Ok(())
}

// --- Vial prefix and sub-command bytes ---
pub const CMD_VIA_VIAL_PREFIX: u8 = 0xFE;
pub const CMD_VIAL_GET_KEYBOARD_ID: u8 = 0x00;
pub const CMD_VIAL_GET_SIZE: u8 = 0x01;
pub const CMD_VIAL_GET_DEFINITION: u8 = 0x02;
pub const CMD_VIAL_GET_ENCODER: u8 = 0x03;
pub const CMD_VIAL_SET_ENCODER: u8 = 0x04;
pub const CMD_VIAL_GET_UNLOCK_STATUS: u8 = 0x05;
pub const CMD_VIAL_UNLOCK_START: u8 = 0x06;
pub const CMD_VIAL_UNLOCK_POLL: u8 = 0x07;
pub const CMD_VIAL_LOCK: u8 = 0x08;
pub const CMD_VIAL_QMK_SETTINGS_QUERY: u8 = 0x09;
pub const CMD_VIAL_QMK_SETTINGS_GET: u8 = 0x0A;
pub const CMD_VIAL_QMK_SETTINGS_SET: u8 = 0x0B;
pub const CMD_VIAL_QMK_SETTINGS_RESET: u8 = 0x0C;
pub const CMD_VIAL_DYNAMIC_ENTRY_OP: u8 = 0x0D;

// --- Vial dynamic entry sub-commands ---
pub const DYNAMIC_VIAL_GET_NUMBER_OF_ENTRIES: u8 = 0x00;
pub const DYNAMIC_VIAL_TAP_DANCE_GET: u8 = 0x01;
pub const DYNAMIC_VIAL_TAP_DANCE_SET: u8 = 0x02;
pub const DYNAMIC_VIAL_COMBO_GET: u8 = 0x03;
pub const DYNAMIC_VIAL_COMBO_SET: u8 = 0x04;
pub const DYNAMIC_VIAL_KEY_OVERRIDE_GET: u8 = 0x05;
pub const DYNAMIC_VIAL_KEY_OVERRIDE_SET: u8 = 0x06;
pub const DYNAMIC_VIAL_ALT_REPEAT_KEY_GET: u8 = 0x07;
pub const DYNAMIC_VIAL_ALT_REPEAT_KEY_SET: u8 = 0x08;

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

pub fn build_via_set_keycode(layer: u8, row: u8, col: u8, keycode: u16) -> [u8; MSG_LEN] {
    let kc = keycode.to_be_bytes();
    packet_with(&[CMD_VIA_SET_KEYCODE, layer, row, col, kc[0], kc[1]])
}

pub fn build_via_macro_get_count() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_MACRO_GET_COUNT])
}

pub fn parse_via_macro_count(resp: &[u8; MSG_LEN]) -> u8 {
    resp[1]
}

pub fn build_via_macro_get_buffer_size() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_MACRO_GET_BUFFER_SIZE])
}

/// VIA macro buffer size is returned as a big-endian 16-bit integer.
pub fn parse_via_macro_buffer_size(resp: &[u8; MSG_LEN]) -> u16 {
    u16::from_be_bytes([resp[1], resp[2]])
}

pub fn build_via_macro_get_buffer(offset: u16, size: u8) -> [u8; MSG_LEN] {
    let off = offset.to_be_bytes();
    packet_with(&[CMD_VIA_MACRO_GET_BUFFER, off[0], off[1], size])
}

pub fn parse_via_macro_chunk(resp: &[u8; MSG_LEN], size: usize) -> Result<&[u8], VialError> {
    if size > BUFFER_FETCH_CHUNK || 4 + size > MSG_LEN {
        return Err(VialError::Protocol(format!(
            "Invalid macro chunk size requested: {size}"
        )));
    }
    Ok(&resp[4..4 + size])
}

pub fn build_via_macro_set_buffer(offset: u16, chunk: &[u8]) -> Result<[u8; MSG_LEN], VialError> {
    if chunk.len() > BUFFER_FETCH_CHUNK {
        return Err(VialError::Protocol(format!(
            "Invalid macro write chunk size: {} (max {BUFFER_FETCH_CHUNK})",
            chunk.len()
        )));
    }
    let off = offset.to_be_bytes();
    let mut pkt = packet_with(&[CMD_VIA_MACRO_SET_BUFFER, off[0], off[1], chunk.len() as u8]);
    pkt[4..4 + chunk.len()].copy_from_slice(chunk);
    Ok(pkt)
}

pub fn build_vial_get_encoder(layer: u8, index: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_ENCODER, layer, index])
}

/// Raw encoder keycodes returned by `CMD_VIAL_GET_ENCODER` (both big-endian).
/// Matches `vial-qmk` (`quantum/vial.c`): `dir 0` (CCW) is bytes `0..2`, `dir 1` (CW) is bytes `2..4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderRaw {
    pub counter_clockwise: u16,
    pub clockwise: u16,
}

pub fn parse_vial_encoder(resp: &[u8; MSG_LEN]) -> EncoderRaw {
    let counter_clockwise = u16::from_be_bytes([resp[0], resp[1]]);
    let clockwise = u16::from_be_bytes([resp[2], resp[3]]);
    EncoderRaw {
        counter_clockwise,
        clockwise,
    }
}

/// Sets one direction of a rotary encoder (`dir`: `0 = CCW`, `1 = CW`, big-endian keycode).
pub fn build_vial_set_encoder(layer: u8, index: u8, dir: u8, keycode: u16) -> [u8; MSG_LEN] {
    let kc = keycode.to_be_bytes();
    packet_with(&[
        CMD_VIA_VIAL_PREFIX,
        CMD_VIAL_SET_ENCODER,
        layer,
        index,
        dir,
        kc[0],
        kc[1],
    ])
}

pub fn build_vial_get_unlock_status() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_GET_UNLOCK_STATUS])
}

pub fn build_vial_unlock_start() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_UNLOCK_START])
}

pub fn build_vial_unlock_poll() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_UNLOCK_POLL])
}

pub fn build_vial_lock() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_LOCK])
}

pub fn build_vial_qmk_settings_query(after_qsid: u16) -> [u8; MSG_LEN] {
    let b = after_qsid.to_le_bytes();
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_QMK_SETTINGS_QUERY, b[0], b[1]])
}

pub fn build_vial_qmk_settings_get(qsid: u16) -> [u8; MSG_LEN] {
    let b = qsid.to_le_bytes();
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_QMK_SETTINGS_GET, b[0], b[1]])
}

pub fn build_vial_qmk_settings_set(
    qsid: u16,
    value_bytes: &[u8],
) -> Result<[u8; MSG_LEN], VialError> {
    if 4 + value_bytes.len() > MSG_LEN {
        return Err(VialError::Protocol(format!(
            "QMK setting payload too large ({} bytes)",
            value_bytes.len()
        )));
    }
    let b = qsid.to_le_bytes();
    let mut pkt = packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_QMK_SETTINGS_SET, b[0], b[1]]);
    pkt[4..4 + value_bytes.len()].copy_from_slice(value_bytes);
    Ok(pkt)
}

pub fn build_vial_qmk_settings_reset() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_QMK_SETTINGS_RESET])
}

pub fn build_vial_dynamic_get_counts() -> [u8; MSG_LEN] {
    packet_with(&[
        CMD_VIA_VIAL_PREFIX,
        CMD_VIAL_DYNAMIC_ENTRY_OP,
        DYNAMIC_VIAL_GET_NUMBER_OF_ENTRIES,
    ])
}

pub fn build_vial_dynamic_get_entry(sub_cmd: u8, idx: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_DYNAMIC_ENTRY_OP, sub_cmd, idx])
}

pub fn build_vial_dynamic_set_entry(
    sub_cmd: u8,
    idx: u8,
    payload: &[u8],
) -> Result<[u8; MSG_LEN], VialError> {
    if 4 + payload.len() > MSG_LEN {
        return Err(VialError::Protocol(format!(
            "Dynamic entry payload too large ({} bytes)",
            payload.len()
        )));
    }
    let mut pkt = packet_with(&[CMD_VIA_VIAL_PREFIX, CMD_VIAL_DYNAMIC_ENTRY_OP, sub_cmd, idx]);
    pkt[4..4 + payload.len()].copy_from_slice(payload);
    Ok(pkt)
}

pub fn build_via_lighting_get_value(id: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_LIGHTING_GET_VALUE, id])
}

pub fn build_via_lighting_set_u8(id: u8, value: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_LIGHTING_SET_VALUE, id, value])
}

pub fn build_via_rgblight_set_color(hue: u8, sat: u8) -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_LIGHTING_SET_VALUE, QMK_RGBLIGHT_COLOR, hue, sat])
}

pub fn build_via_lighting_save() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_LIGHTING_SAVE])
}

pub fn build_vialrgb_get_supported(after_effect: u16) -> [u8; MSG_LEN] {
    let b = after_effect.to_le_bytes();
    packet_with(&[
        CMD_VIA_LIGHTING_GET_VALUE,
        VIALRGB_GET_SUPPORTED,
        b[0],
        b[1],
    ])
}

pub fn build_vialrgb_set_mode(mode: u16, speed: u8, hue: u8, sat: u8, val: u8) -> [u8; MSG_LEN] {
    let m = mode.to_le_bytes();
    packet_with(&[
        CMD_VIA_LIGHTING_SET_VALUE,
        VIALRGB_SET_MODE,
        m[0],
        m[1],
        speed,
        hue,
        sat,
        val,
    ])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlockStatus {
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub unlock_keys: Vec<(u8, u8)>,
}

/// Reply returned by `CMD_VIAL_UNLOCK_POLL`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockPollResult {
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub counter: u8,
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

pub fn parse_vial_unlock_poll(resp: &[u8; MSG_LEN]) -> UnlockPollResult {
    UnlockPollResult {
        unlocked: resp[0] != 0,
        unlock_in_progress: resp[1] != 0,
        counter: resp[2],
    }
}

pub fn build_via_get_layout_options() -> [u8; MSG_LEN] {
    packet_with(&[CMD_VIA_GET_KEYBOARD_VALUE, VIA_LAYOUT_OPTIONS])
}

pub fn build_via_set_layout_options(options: u32) -> [u8; MSG_LEN] {
    let b = options.to_be_bytes();
    packet_with(&[
        CMD_VIA_SET_KEYBOARD_VALUE,
        VIA_LAYOUT_OPTIONS,
        b[0],
        b[1],
        b[2],
        b[3],
    ])
}

pub fn parse_via_layout_options(resp: &[u8; MSG_LEN]) -> u32 {
    u32::from_be_bytes([resp[2], resp[3], resp[4], resp[5]])
}

/// Builds a `VIA_SWITCH_MATRIX_STATE` request.
/// VIA protocol v9 ignores byte 2 (`row_offset`), while v12+ uses it to page large matrices.
pub fn build_via_get_matrix_state(row_offset: u8) -> [u8; MSG_LEN] {
    packet_with(&[
        CMD_VIA_GET_KEYBOARD_VALUE,
        VIA_SWITCH_MATRIX_STATE,
        row_offset,
    ])
}

/// Unpacks big-endian row bitmasks from a `VIA_SWITCH_MATRIX_STATE` reply.
///
/// Within each row slice, column `0` is the least-significant bit of the last byte.
pub fn parse_via_matrix_state(
    resp: &[u8; MSG_LEN],
    start_byte: usize,
    rows_in_chunk: usize,
    cols: usize,
) -> Vec<Vec<bool>> {
    let row_bytes = cols.div_ceil(8);
    let mut rows = Vec::with_capacity(rows_in_chunk);
    if row_bytes == 0 {
        return rows;
    }

    for r in 0..rows_in_chunk {
        let row_start = start_byte + r * row_bytes;
        let row_end = row_start + row_bytes;
        if row_end > MSG_LEN {
            break;
        }
        let slice = &resp[row_start..row_end];
        let mut row_state = Vec::with_capacity(cols);
        for c in 0..cols {
            let byte_idx = row_bytes - 1 - (c / 8);
            let bit = c % 8;
            row_state.push(((slice[byte_idx] >> bit) & 1) != 0);
        }
        rows.push(row_state);
    }

    rows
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
    fn encoder_keycodes_are_big_endian_ccw_then_cw() {
        let mut resp = [0u8; MSG_LEN];
        resp[0..2].copy_from_slice(&0x00AAu16.to_be_bytes()); // CCW (dir 0)
        resp[2..4].copy_from_slice(&0x00A9u16.to_be_bytes()); // CW (dir 1)
        assert_eq!(
            parse_vial_encoder(&resp),
            EncoderRaw {
                counter_clockwise: 0x00AA,
                clockwise: 0x00A9
            }
        );

        let set_pkt = build_vial_set_encoder(1, 0, 1, 0x00AB);
        assert_eq!(&set_pkt[0..7], &[0xFE, 0x04, 1, 0, 1, 0x00, 0xAB]);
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
    fn set_keycode_unlock_poll_and_lock_packets() {
        let kc_pkt = build_via_set_keycode(2, 1, 3, 0x5221);
        assert_eq!(&kc_pkt[0..6], &[0x05, 2, 1, 3, 0x52, 0x21]);

        let start = build_vial_unlock_start();
        assert_eq!(&start[0..2], &[0xFE, 0x06]);

        let poll = build_vial_unlock_poll();
        assert_eq!(&poll[0..2], &[0xFE, 0x07]);

        let mut poll_resp = [0u8; MSG_LEN];
        poll_resp[0] = 0;
        poll_resp[1] = 1;
        poll_resp[2] = 12;
        assert_eq!(
            parse_vial_unlock_poll(&poll_resp),
            UnlockPollResult {
                unlocked: false,
                unlock_in_progress: true,
                counter: 12,
            }
        );

        let lock = build_vial_lock();
        assert_eq!(&lock[0..2], &[0xFE, 0x08]);
    }

    #[test]
    fn layout_options_is_big_endian() {
        let mut resp = [0u8; MSG_LEN];
        resp[2..6].copy_from_slice(&0x0000_0005u32.to_be_bytes());
        assert_eq!(parse_via_layout_options(&resp), 5);

        let pkt = build_via_set_layout_options(0x0102_0304);
        assert_eq!(&pkt[0..6], &[0x03, 0x02, 0x01, 0x02, 0x03, 0x04]);
    }

    #[test]
    fn matrix_state_unpacks_single_and_multi_byte_rows() {
        let req = build_via_get_matrix_state(2);
        assert_eq!(&req[0..3], &[0x02, 0x03, 2]);

        // 5 columns -> 1 byte per row
        let mut resp = [0u8; MSG_LEN];
        resp[2] = 0b0001_0001; // cols 0 and 4
        resp[3] = 0b0000_0100; // col 2
        let rows = parse_via_matrix_state(&resp, 2, 2, 5);
        assert_eq!(
            rows,
            vec![
                vec![true, false, false, false, true],
                vec![false, false, true, false, false],
            ]
        );

        // 10 columns -> 2 bytes per row (big-endian: high byte first, low byte second)
        let mut wide_resp = [0u8; MSG_LEN];
        wide_resp[3] = 0b0000_0010; // col 9
        wide_resp[4] = 0b0000_0001; // col 0
        let wide_rows = parse_via_matrix_state(&wide_resp, 3, 1, 10);
        assert_eq!(wide_rows.len(), 1);
        assert!(wide_rows[0][0]);
        assert!(wide_rows[0][9]);
        assert_eq!(wide_rows[0].iter().filter(|&&b| b).count(), 2);
    }

    #[test]
    fn macro_packets_use_big_endian_offsets_and_bounds_checks() {
        let count_pkt = build_via_macro_get_count();
        assert_eq!(count_pkt[0], CMD_VIA_MACRO_GET_COUNT);
        let mut count_resp = [0u8; MSG_LEN];
        count_resp[1] = 16;
        assert_eq!(parse_via_macro_count(&count_resp), 16);

        let size_pkt = build_via_macro_get_buffer_size();
        assert_eq!(size_pkt[0], CMD_VIA_MACRO_GET_BUFFER_SIZE);
        let mut size_resp = [0u8; MSG_LEN];
        size_resp[1..3].copy_from_slice(&0x03D6u16.to_be_bytes());
        assert_eq!(parse_via_macro_buffer_size(&size_resp), 982);

        let get_pkt = build_via_macro_get_buffer(0x012C, 28);
        assert_eq!(&get_pkt[0..4], &[0x0E, 0x01, 0x2C, 28]);

        let mut get_resp = [0u8; MSG_LEN];
        get_resp[4..7].copy_from_slice(b"abc");
        assert_eq!(parse_via_macro_chunk(&get_resp, 3).unwrap(), b"abc");
        assert!(parse_via_macro_chunk(&get_resp, 29).is_err());

        let set_pkt = build_via_macro_set_buffer(0x001C, b"hi!").expect("valid write chunk");
        assert_eq!(&set_pkt[0..7], &[0x0F, 0x00, 0x1C, 3, b'h', b'i', b'!']);
        assert!(build_via_macro_set_buffer(0, &[0u8; 29]).is_err());
    }

    #[test]
    fn dynamic_entry_packets_match_protocol_layout() {
        assert_eq!(
            &build_vial_dynamic_get_counts()[0..3],
            &[CMD_VIA_VIAL_PREFIX, CMD_VIAL_DYNAMIC_ENTRY_OP, 0x00]
        );
        assert_eq!(
            &build_vial_dynamic_get_entry(DYNAMIC_VIAL_TAP_DANCE_GET, 3)[0..4],
            &[CMD_VIA_VIAL_PREFIX, CMD_VIAL_DYNAMIC_ENTRY_OP, 0x01, 3]
        );
        let set_pkt =
            build_vial_dynamic_set_entry(DYNAMIC_VIAL_COMBO_SET, 2, &[1, 2, 3, 4]).unwrap();
        assert_eq!(
            &set_pkt[0..8],
            &[
                CMD_VIA_VIAL_PREFIX,
                CMD_VIAL_DYNAMIC_ENTRY_OP,
                0x04,
                2,
                1,
                2,
                3,
                4
            ]
        );
        assert!(build_vial_dynamic_set_entry(DYNAMIC_VIAL_COMBO_SET, 0, &[0u8; 29]).is_err());
    }
}
