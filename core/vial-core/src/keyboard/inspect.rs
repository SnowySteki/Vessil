use std::collections::BTreeMap;
use std::io::{self, Cursor, Write};

use serde_json::Value;

use crate::dynamic::{
    parse_dynamic_counts, AltRepeatKeyEntry, ComboEntry, DynamicCounts, KeyOverrideEntry,
    TapDanceEntry,
};
use crate::error::VialError;
use crate::keycodes::decode_keycode_for_protocol;
use crate::kle::parse_kle_keymap;
use crate::lighting::{
    qmk_rgblight_effects, vialrgb_effects_from_ids, BacklightState, LightingState, RgblightState,
    VialRgbState,
};
use crate::macros::{deserialize_macros, MacroAction};
use crate::protocol::{
    build_via_get_layer_count, build_via_get_layout_options, build_via_get_protocol_version,
    build_via_keymap_get_buffer, build_via_lighting_get_value, build_via_macro_get_buffer,
    build_via_macro_get_buffer_size, build_via_macro_get_count, build_vial_dynamic_get_counts,
    build_vial_dynamic_get_entry, build_vial_get_definition, build_vial_get_encoder,
    build_vial_get_keyboard_id, build_vial_get_size, build_vial_get_unlock_status,
    build_vial_qmk_settings_get, build_vial_qmk_settings_query, build_vialrgb_get_supported,
    check_via_reply, parse_via_keymap_chunk, parse_via_layer_count, parse_via_layout_options,
    parse_via_macro_buffer_size, parse_via_macro_chunk, parse_via_macro_count,
    parse_via_protocol_version, parse_vial_encoder, parse_vial_keyboard_id, parse_vial_size,
    parse_vial_unlock_status, BUFFER_FETCH_CHUNK, CMD_VIA_GET_KEYBOARD_VALUE,
    CMD_VIA_GET_LAYER_COUNT, CMD_VIA_GET_PROTOCOL_VERSION, CMD_VIA_KEYMAP_GET_BUFFER,
    CMD_VIA_LIGHTING_GET_VALUE, CMD_VIA_MACRO_GET_BUFFER, CMD_VIA_MACRO_GET_BUFFER_SIZE,
    CMD_VIA_MACRO_GET_COUNT, CMD_VIA_UNHANDLED, CMD_VIA_VIAL_PREFIX,
    DYNAMIC_VIAL_ALT_REPEAT_KEY_GET, DYNAMIC_VIAL_COMBO_GET, DYNAMIC_VIAL_KEY_OVERRIDE_GET,
    DYNAMIC_VIAL_TAP_DANCE_GET, MAX_DECOMPRESSED_DEFINITION_BYTES, MAX_DEFINITION_BYTES,
    MAX_KEYMAP_BYTES, MAX_LAYERS, MAX_MACRO_BUFFER_BYTES, MAX_MATRIX_DIM, MSG_LEN,
    QMK_BACKLIGHT_BRIGHTNESS, QMK_BACKLIGHT_EFFECT, QMK_RGBLIGHT_BRIGHTNESS, QMK_RGBLIGHT_COLOR,
    QMK_RGBLIGHT_EFFECT, QMK_RGBLIGHT_EFFECT_SPEED, VIALRGB_GET_INFO, VIALRGB_GET_MODE,
    VIAL_PROTOCOL_ADVANCED_MACROS, VIAL_PROTOCOL_DYNAMIC, VIAL_PROTOCOL_EXT_MACROS,
    VIAL_PROTOCOL_KEYCODES_V6, VIAL_PROTOCOL_KEY_OVERRIDE, VIAL_PROTOCOL_QMK_SETTINGS,
};
use crate::qmk_settings::{decode_qsid_value, qsid_width};
use crate::transport::HidTransport;

use super::{
    decode_layout_options, effective_keycode_protocol, effective_macro_protocol, EncoderBinding,
    KeyboardSnapshot, LayoutOption,
};

/// Writer that refuses to grow past a fixed byte cap (guards against malformed compressed streams).
struct BoundedWriter {
    buf: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl BoundedWriter {
    fn new(limit: usize) -> Self {
        Self {
            buf: Vec::new(),
            limit,
            exceeded: false,
        }
    }
}

impl Write for BoundedWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let next_len = self.buf.len().saturating_add(data.len());
        if next_len > self.limit {
            self.exceeded = true;
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decompressed definition exceeded safety limit",
            ));
        }
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Standard 6-byte magic header for `.xz` streams (first byte is `0xFD` = 253).
pub(super) const XZ_MAGIC: [u8; 6] = [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00];
/// Maximum LZMA/LZMA2 dictionary working memory allowed when decompressing keyboard definitions.
pub(super) const MAX_DECOMPRESSION_MEM_BYTES: u64 = 16 * 1024 * 1024;
/// Maximum number of rotary encoders accepted from a keyboard definition.
const MAX_ENCODERS: usize = 64;

/// Decompresses either an `.xz` stream (used by real `vial-qmk` firmware) or a raw `.lzma` stream,
/// matching Python's `lzma.decompress()` default `FORMAT_AUTO` behavior.
pub(super) fn decompress_definition(compressed: &[u8]) -> Result<Vec<u8>, VialError> {
    decompress_definition_with_limit(compressed, MAX_DECOMPRESSED_DEFINITION_BYTES)
}

/// Reads an XZ variable-length integer (multibyte unsigned integer) from `data[pos..]`.
fn read_xz_vli(data: &[u8], pos: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..63).step_by(7) {
        let b = *data.get(*pos)?;
        *pos += 1;
        out |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Some(out);
        }
    }
    None
}

/// Checks every XZ block header before invoking `lzma_rs::xz_decompress` so a tiny crafted
/// stream cannot request a multi-GiB LZMA2 dictionary allocation.
pub(super) fn validate_xz_dictionary_limit(
    compressed: &[u8],
    max_mem: u64,
) -> Result<(), VialError> {
    // Minimum XZ stream header (12 bytes) + 1 byte block header size/end marker.
    if compressed.len() < 13 || !compressed.starts_with(&XZ_MAGIC) {
        return Err(VialError::Decompression("Truncated XZ header".into()));
    }
    // First block header starts immediately after the 12-byte stream header.
    let bh_start = 12usize;
    let bh_size_byte = compressed[bh_start];
    if bh_size_byte == 0 {
        return Ok(());
    }
    let bh_len = (usize::from(bh_size_byte) + 1) * 4;
    let bh_end = bh_start.saturating_add(bh_len);
    if bh_end > compressed.len() || bh_len < 8 {
        return Err(VialError::Decompression(
            "Truncated or invalid XZ block header".into(),
        ));
    }
    let header = &compressed[bh_start..bh_end - 4]; // exclude 4-byte CRC32
    let mut pos = 1usize;
    let flags = *header
        .get(pos)
        .ok_or_else(|| VialError::Decompression("Missing XZ block flags".into()))?;
    pos += 1;
    let num_filters = usize::from(flags & 0x03) + 1;
    if (flags & 0x40) != 0 {
        read_xz_vli(header, &mut pos)
            .ok_or_else(|| VialError::Decompression("Invalid XZ compressed size".into()))?;
    }
    if (flags & 0x80) != 0 {
        read_xz_vli(header, &mut pos)
            .ok_or_else(|| VialError::Decompression("Invalid XZ uncompressed size".into()))?;
    }
    for _ in 0..num_filters {
        let filter_id = read_xz_vli(header, &mut pos)
            .ok_or_else(|| VialError::Decompression("Invalid XZ filter ID".into()))?;
        let props_len = read_xz_vli(header, &mut pos)
            .ok_or_else(|| VialError::Decompression("Invalid XZ filter props length".into()))?
            as usize;
        let props_end = pos.saturating_add(props_len);
        let props = header
            .get(pos..props_end)
            .ok_or_else(|| VialError::Decompression("Truncated XZ filter properties".into()))?;
        pos = props_end;

        // Filter ID 0x21 is LZMA2, whose single property byte encodes the dictionary size.
        if filter_id == 0x21 && props.len() == 1 {
            let p = props[0] & 0x3F;
            let dict_size: u64 = if p > 40 {
                return Err(VialError::Decompression(
                    "Invalid LZMA2 dictionary size property".into(),
                ));
            } else if p == 40 {
                u64::from(u32::MAX)
            } else {
                (2u64 | u64::from(p & 1)) << (p / 2 + 11)
            };
            if dict_size > max_mem {
                return Err(VialError::Decompression(format!(
                    "Compressed definition requests {dict_size} bytes of dictionary memory (limit {max_mem})"
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn decompress_definition_with_limit(
    compressed: &[u8],
    limit: usize,
) -> Result<Vec<u8>, VialError> {
    let mut reader = Cursor::new(compressed);
    let mut writer = BoundedWriter::new(limit);
    let result = if compressed.starts_with(&XZ_MAGIC) {
        validate_xz_dictionary_limit(compressed, MAX_DECOMPRESSION_MEM_BYTES)?;
        lzma_rs::xz_decompress(&mut reader, &mut writer)
    } else {
        let opts = lzma_rs::decompress::Options {
            memlimit: Some(MAX_DECOMPRESSION_MEM_BYTES as usize),
            ..Default::default()
        };
        lzma_rs::lzma_decompress_with_options(&mut reader, &mut writer, &opts)
    };

    if writer.exceeded {
        return Err(VialError::DefinitionTooLarge {
            actual: limit.saturating_add(1),
            limit,
        });
    }
    result.map_err(|e| VialError::Decompression(e.to_string()))?;
    Ok(writer.buf)
}

/// Reads all metadata, layout geometry, keymap, encoders, and lock state from a keyboard.
///
/// This function is **100% read-only**: it never sends any command that modifies EEPROM or settings.
pub fn inspect_keyboard<T: HidTransport>(transport: &mut T) -> Result<KeyboardSnapshot, VialError> {
    inspect_keyboard_with_sideload(transport, None)
}

/// Reads a keyboard snapshot, optionally using a sideloaded VIA `.json` definition instead of
/// querying Vial's on-device definition, unlock status, dynamic entries, or QMK Settings.
pub fn inspect_keyboard_with_sideload<T: HidTransport>(
    transport: &mut T,
    sideload_definition: Option<Value>,
) -> Result<KeyboardSnapshot, VialError> {
    // 1. Handshake: VIA protocol version (+ Vial ID when not sideloading)
    let via_resp = transport.send_recv(&build_via_get_protocol_version())?;
    check_via_reply(&via_resp, CMD_VIA_GET_PROTOCOL_VERSION)?;
    let via_protocol = parse_via_protocol_version(&via_resp);

    let is_sideloaded = sideload_definition.is_some();
    let (vial_protocol, keyboard_uid, total_size, definition) = if let Some(def) =
        sideload_definition
    {
        (0u32, "0x0000000000000000".to_string(), 0usize, def)
    } else {
        let id_resp = transport.send_recv(&build_vial_get_keyboard_id())?;
        let (vp, uid_num) = parse_vial_keyboard_id(&id_resp);
        let uid_str = format!("0x{uid_num:016X}");

        // 2. Download compressed keyboard definition with strict size cap
        let size_resp = transport.send_recv(&build_vial_get_size())?;
        if size_resp[0] == CMD_VIA_UNHANDLED && size_resp[1] == 0x01 && size_resp[2] == 0 {
            return Err(VialError::Unsupported(
                    "Device does not appear to be a Vial keyboard. Use Sideload JSON for VIA-only keyboards."
                        .into(),
                ));
        }
        let size = parse_vial_size(&size_resp) as usize;
        if size == 0 {
            return Err(VialError::Unsupported(
                    "Keyboard reported an empty Vial definition. Use Sideload JSON for VIA-only keyboards."
                        .into(),
                ));
        }
        if size > MAX_DEFINITION_BYTES {
            return Err(VialError::DefinitionTooLarge {
                actual: size,
                limit: MAX_DEFINITION_BYTES,
            });
        }

        let mut compressed = Vec::with_capacity(size);
        let mut block: u32 = 0;
        let mut remaining = size;
        while remaining > 0 {
            let chunk_resp = transport.send_recv(&build_vial_get_definition(block))?;
            let take = remaining.min(MSG_LEN);
            compressed.extend_from_slice(&chunk_resp[..take]);
            remaining -= take;
            block = block
                .checked_add(1)
                .ok_or_else(|| VialError::Protocol("Definition block counter overflow".into()))?;
        }

        // 3. Decompress XZ or LZMA payload with a strict output cap and parse JSON
        let decompressed = decompress_definition(&compressed)?;
        let def: Value = serde_json::from_slice(&decompressed)?;
        (vp, uid_str, size, def)
    };

    let kc_proto = effective_keycode_protocol(is_sideloaded, via_protocol, vial_protocol);
    let macro_proto = effective_macro_protocol(is_sideloaded, via_protocol, vial_protocol);
    let macro_supports_delays = macro_proto >= VIAL_PROTOCOL_ADVANCED_MACROS;
    let macro_supports_ext_keycodes = !is_sideloaded && vial_protocol >= VIAL_PROTOCOL_EXT_MACROS;

    // 4. Extract matrix dimensions, layout options, and physical KLE geometry
    let name = definition
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Unknown Vial Keyboard")
        .to_string();

    let rows_u64 = definition
        .get("matrix")
        .and_then(|m| m.get("rows"))
        .and_then(Value::as_u64)
        .ok_or_else(|| VialError::InvalidLayout("Missing matrix.rows in definition".into()))?;
    let cols_u64 = definition
        .get("matrix")
        .and_then(|m| m.get("cols"))
        .and_then(Value::as_u64)
        .ok_or_else(|| VialError::InvalidLayout("Missing matrix.cols in definition".into()))?;

    let rows = rows_u64 as usize;
    let cols = cols_u64 as usize;
    if rows == 0 || cols == 0 || rows > MAX_MATRIX_DIM || cols > MAX_MATRIX_DIM {
        return Err(VialError::InvalidLayout(format!(
            "Unsupported matrix size {rows}x{cols} (must be 1..={MAX_MATRIX_DIM})"
        )));
    }

    let layout_options = parse_layout_options(&definition);

    let keymap_rows = definition
        .get("layouts")
        .and_then(|l| l.get("keymap"))
        .and_then(Value::as_array)
        .ok_or_else(|| VialError::InvalidLayout("Missing layouts.keymap array".into()))?;
    let keys = parse_kle_keymap(keymap_rows)?;

    // Verify key matrix references stay inside declared bounds
    let mut encoder_indices = Vec::new();
    for key in &keys {
        if let (Some(r), Some(c)) = (key.row, key.col) {
            if !key.is_decal && (r as usize >= rows || c as usize >= cols) {
                return Err(VialError::InvalidLayout(format!(
                    "Key references matrix ({r},{c}), outside declared {rows}x{cols}"
                )));
            }
        }
        if let Some(idx) = key.encoder_index {
            if !encoder_indices.contains(&idx) {
                encoder_indices.push(idx);
            }
        }
    }
    encoder_indices.sort_unstable();
    if encoder_indices.len() > MAX_ENCODERS {
        return Err(VialError::InvalidLayout(format!(
            "Too many encoders defined ({}, limit {MAX_ENCODERS})",
            encoder_indices.len()
        )));
    }

    // 5. Read layer count and full keymap buffer (big-endian u16 per key)
    let layer_resp = transport.send_recv(&build_via_get_layer_count())?;
    check_via_reply(&layer_resp, CMD_VIA_GET_LAYER_COUNT)?;
    let layers = parse_via_layer_count(&layer_resp) as usize;
    if layers == 0 || layers > MAX_LAYERS {
        return Err(VialError::Protocol(format!(
            "Unsupported layer count: {layers} (expected 1..={MAX_LAYERS})"
        )));
    }

    let keymap_bytes_len = layers
        .checked_mul(rows)
        .and_then(|n| n.checked_mul(cols))
        .and_then(|n| n.checked_mul(2))
        .ok_or_else(|| VialError::Protocol("Keymap size overflow".into()))?;
    if keymap_bytes_len > MAX_KEYMAP_BYTES {
        return Err(VialError::Protocol(format!(
            "Keymap size ({keymap_bytes_len} bytes) exceeds VIA 16-bit offset limit"
        )));
    }

    let mut raw_keymap = Vec::with_capacity(keymap_bytes_len);
    let mut offset: usize = 0;
    while offset < keymap_bytes_len {
        let chunk_len = (keymap_bytes_len - offset).min(BUFFER_FETCH_CHUNK);
        let resp =
            transport.send_recv(&build_via_keymap_get_buffer(offset as u16, chunk_len as u8))?;
        check_via_reply(&resp, CMD_VIA_KEYMAP_GET_BUFFER)?;
        let chunk = parse_via_keymap_chunk(&resp, chunk_len)?;
        raw_keymap.extend_from_slice(chunk);
        offset += chunk_len;
    }

    let mut keymap = Vec::with_capacity(layers);
    for layer in 0..layers {
        let mut layer_rows = Vec::with_capacity(rows);
        for row in 0..rows {
            let mut row_keys = Vec::with_capacity(cols);
            for col in 0..cols {
                let byte_pos = (layer * rows * cols + row * cols + col) * 2;
                let code = u16::from_be_bytes([raw_keymap[byte_pos], raw_keymap[byte_pos + 1]]);
                row_keys.push(decode_keycode_for_protocol(code, kc_proto));
            }
            layer_rows.push(row_keys);
        }
        keymap.push(layer_rows);
    }

    // 6. Read encoder bindings for every layer and encoder (skip when sideloading plain VIA JSON)
    let mut encoders = Vec::with_capacity(layers);
    for layer in 0..layers {
        let mut layer_encoders = Vec::with_capacity(encoder_indices.len());
        if !is_sideloaded {
            for &enc_idx in &encoder_indices {
                let resp = transport.send_recv(&build_vial_get_encoder(layer as u8, enc_idx))?;
                let raw = parse_vial_encoder(&resp);
                layer_encoders.push(EncoderBinding {
                    encoder_index: enc_idx,
                    clockwise: decode_keycode_for_protocol(raw.clockwise, kc_proto),
                    counter_clockwise: decode_keycode_for_protocol(raw.counter_clockwise, kc_proto),
                });
            }
        }
        encoders.push(layer_encoders);
    }

    // 7. Read current layout options bitfield (only if the keyboard defines options)
    let layout_options_value = if !layout_options.is_empty() {
        let resp = transport.send_recv(&build_via_get_layout_options())?;
        check_via_reply(&resp, CMD_VIA_GET_KEYBOARD_VALUE)?;
        Some(parse_via_layout_options(&resp))
    } else {
        None
    };
    let layout_option_values = layout_options_value
        .map(|packed| decode_layout_options(&layout_options, packed))
        .unwrap_or_default();

    // 8. Read macro metadata and macro buffer (stops early once all NUL terminators are read)
    let macro_state = read_macros_from_transport(transport, macro_proto)?;

    // 9. Read dynamic entries (Tap Dance, Combos, Key Overrides, Alt Repeat Key)
    let dynamic_state = if is_sideloaded {
        DynamicReadState {
            counts: DynamicCounts::default(),
            tap_dance: Vec::new(),
            combos: Vec::new(),
            key_overrides: Vec::new(),
            alt_repeat_keys: Vec::new(),
        }
    } else {
        read_dynamic_from_transport(transport, vial_protocol)?
    };

    // 10. Read lighting state (QMK Backlight, QMK RGBLight, VialRGB) if declared in definition
    let lighting = read_lighting_from_transport(transport, &definition)?;

    // 11. Read supported QMK Settings (when Vial protocol >= 4 and not sideloaded)
    let (supported_qmk_settings, qmk_settings) = if is_sideloaded {
        (Vec::new(), BTreeMap::new())
    } else {
        read_qmk_settings_from_transport(transport, vial_protocol)?
    };

    // 12. Read Vial security unlock status (VIA sideloaded keyboards are always unlocked)
    let (unlocked, unlock_in_progress, unlock_keys) = if is_sideloaded {
        (true, false, Vec::new())
    } else {
        let unlock_resp = transport.send_recv(&build_vial_get_unlock_status())?;
        let unlock = parse_vial_unlock_status(&unlock_resp);
        (
            unlock.unlocked,
            unlock.unlock_in_progress,
            unlock.unlock_keys,
        )
    };

    Ok(KeyboardSnapshot {
        name,
        via_protocol,
        vial_protocol,
        keyboard_uid,
        rows: rows as u8,
        cols: cols as u8,
        layers: layers as u8,
        unlocked,
        unlock_in_progress,
        unlock_keys,
        definition_bytes: total_size,
        layout_options_value,
        layout_option_values,
        layout_options,
        keys,
        keymap,
        encoders,
        macro_count: macro_state.count,
        macro_memory: macro_state.memory,
        macro_used_bytes: macro_state.used_bytes,
        macros: macro_state.macros,
        tap_dance_count: dynamic_state.counts.tap_dance,
        combo_count: dynamic_state.counts.combo,
        key_override_count: dynamic_state.counts.key_override,
        alt_repeat_key_count: dynamic_state.counts.alt_repeat_key,
        tap_dance: dynamic_state.tap_dance,
        combos: dynamic_state.combos,
        key_overrides: dynamic_state.key_overrides,
        alt_repeat_keys: dynamic_state.alt_repeat_keys,
        lighting,
        supported_qmk_settings,
        qmk_settings,
        is_sideloaded,
        effective_keycode_protocol: kc_proto,
        effective_macro_protocol: macro_proto,
        macro_supports_delays,
        macro_supports_ext_keycodes,
        read_only: false,
    })
}

pub(super) fn read_qmk_settings_from_transport<T: HidTransport>(
    transport: &mut T,
    vial_protocol: u32,
) -> Result<(Vec<u16>, BTreeMap<u16, u32>), VialError> {
    if vial_protocol < VIAL_PROTOCOL_QMK_SETTINGS {
        return Ok((Vec::new(), BTreeMap::new()));
    }

    let mut supported = Vec::new();
    let mut cur = 0u16;
    for _ in 0..64 {
        if cur == 0xFFFF {
            break;
        }
        let resp = transport.send_recv(&build_vial_qmk_settings_query(cur))?;
        // Detect unhandled firmware echoing [0xFE, 0x09, ...] or [0xFF, 0x09, ...].
        if resp[0] == CMD_VIA_VIAL_PREFIX || resp[0] == CMD_VIA_UNHANDLED {
            break;
        }
        let mut next_cur = cur;
        let mut saw_end = false;
        for pair in resp.as_chunks::<2>().0 {
            let qsid = u16::from_le_bytes([pair[0], pair[1]]);
            if qsid == 0xFFFF {
                saw_end = true;
                break;
            }
            if qsid == 0 || qsid_width(qsid).is_none() {
                continue;
            }
            if !supported.contains(&qsid) {
                supported.push(qsid);
            }
            if qsid > next_cur {
                next_cur = qsid;
            }
        }
        if saw_end || next_cur <= cur {
            break;
        }
        cur = next_cur;
    }

    let mut values = BTreeMap::new();
    for &qsid in &supported {
        if qsid_width(qsid).is_none() {
            continue;
        }
        let resp = transport.send_recv(&build_vial_qmk_settings_get(qsid))?;
        if resp[0] == 0 {
            if let Ok(val) = decode_qsid_value(qsid, &resp[1..]) {
                values.insert(qsid, val);
            }
        }
    }

    supported.sort_unstable();
    Ok((supported, values))
}

fn read_lighting_from_transport<T: HidTransport>(
    transport: &mut T,
    definition: &Value,
) -> Result<LightingState, VialError> {
    // Support both string form ("lighting": "qmk_rgblight") and VIA v3 object form
    // ("lighting": { "extends": "qmk_rgblight" }).
    let kind = match definition.get("lighting") {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Object(map)) => map.get("extends").and_then(Value::as_str).unwrap_or(""),
        _ => "",
    };

    let has_backlight = matches!(kind, "qmk_backlight" | "qmk_backlight_rgblight");
    let has_rgblight = matches!(kind, "qmk_rgblight" | "qmk_backlight_rgblight");
    let has_vialrgb = kind == "vialrgb";

    let backlight = if has_backlight {
        let br = transport.send_recv(&build_via_lighting_get_value(QMK_BACKLIGHT_BRIGHTNESS))?;
        check_via_reply(&br, CMD_VIA_LIGHTING_GET_VALUE)?;
        let ef = transport.send_recv(&build_via_lighting_get_value(QMK_BACKLIGHT_EFFECT))?;
        check_via_reply(&ef, CMD_VIA_LIGHTING_GET_VALUE)?;
        Some(BacklightState {
            brightness: br[2],
            breathing: ef[2] != 0,
        })
    } else {
        None
    };

    let rgblight = if has_rgblight {
        let br = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_BRIGHTNESS))?;
        check_via_reply(&br, CMD_VIA_LIGHTING_GET_VALUE)?;
        let ef = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_EFFECT))?;
        check_via_reply(&ef, CMD_VIA_LIGHTING_GET_VALUE)?;
        let sp = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_EFFECT_SPEED))?;
        check_via_reply(&sp, CMD_VIA_LIGHTING_GET_VALUE)?;
        let co = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_COLOR))?;
        check_via_reply(&co, CMD_VIA_LIGHTING_GET_VALUE)?;
        Some(RgblightState {
            brightness: br[2],
            effect: ef[2],
            speed: sp[2],
            hue: co[2],
            sat: co[3],
            effects: qmk_rgblight_effects(),
        })
    } else {
        None
    };

    let vialrgb = if has_vialrgb {
        let info = transport.send_recv(&build_via_lighting_get_value(VIALRGB_GET_INFO))?;
        check_via_reply(&info, CMD_VIA_LIGHTING_GET_VALUE)?;
        let version = u16::from_le_bytes([info[2], info[3]]);
        let maximum_brightness = info[4];
        if version == 1 {
            let mut ids = vec![0u16];
            let mut max_effect = 0u16;
            // Bounded loop protects against broken firmware returning non-advancing IDs.
            for _ in 0..64 {
                if max_effect == 0xFFFF {
                    break;
                }
                let resp = transport.send_recv(&build_vialrgb_get_supported(max_effect))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_GET_VALUE)?;
                let mut next_max = max_effect;
                let mut saw_end = false;
                for pair in resp[2..].as_chunks::<2>().0 {
                    let val = u16::from_le_bytes([pair[0], pair[1]]);
                    if val == 0xFFFF {
                        saw_end = true;
                        break;
                    }
                    if !ids.contains(&val) {
                        ids.push(val);
                    }
                    if val > next_max {
                        next_max = val;
                    }
                }
                if saw_end || next_max <= max_effect {
                    break;
                }
                max_effect = next_max;
            }
            let mode_resp = transport.send_recv(&build_via_lighting_get_value(VIALRGB_GET_MODE))?;
            check_via_reply(&mode_resp, CMD_VIA_LIGHTING_GET_VALUE)?;
            let mode = u16::from_le_bytes([mode_resp[2], mode_resp[3]]);
            let speed = mode_resp[4];
            let hue = mode_resp[5];
            let sat = mode_resp[6];
            let val = mode_resp[7];
            Some(VialRgbState {
                version,
                maximum_brightness,
                mode,
                speed,
                hue,
                sat,
                val,
                supported_effects: vialrgb_effects_from_ids(&ids),
            })
        } else {
            None
        }
    } else {
        None
    };

    Ok(LightingState {
        backlight,
        rgblight,
        vialrgb,
    })
}

struct DynamicReadState {
    counts: DynamicCounts,
    tap_dance: Vec<TapDanceEntry>,
    combos: Vec<ComboEntry>,
    key_overrides: Vec<KeyOverrideEntry>,
    alt_repeat_keys: Vec<AltRepeatKeyEntry>,
}

fn read_dynamic_from_transport<T: HidTransport>(
    transport: &mut T,
    vial_protocol: u32,
) -> Result<DynamicReadState, VialError> {
    if vial_protocol < VIAL_PROTOCOL_DYNAMIC {
        return Ok(DynamicReadState {
            counts: DynamicCounts::default(),
            tap_dance: Vec::new(),
            combos: Vec::new(),
            key_overrides: Vec::new(),
            alt_repeat_keys: Vec::new(),
        });
    }

    let counts_resp = transport.send_recv(&build_vial_dynamic_get_counts())?;
    // Guard against unhandled 0xFE / 0xFF echo from older firmware.
    if counts_resp[0] == CMD_VIA_UNHANDLED && counts_resp[1] == 0x0D {
        return Ok(DynamicReadState {
            counts: DynamicCounts::default(),
            tap_dance: Vec::new(),
            combos: Vec::new(),
            key_overrides: Vec::new(),
            alt_repeat_keys: Vec::new(),
        });
    }
    let mut counts = parse_dynamic_counts(&counts_resp);
    if vial_protocol < VIAL_PROTOCOL_KEY_OVERRIDE {
        counts.key_override = 0;
    }
    if vial_protocol < VIAL_PROTOCOL_KEYCODES_V6 {
        counts.alt_repeat_key = 0;
    }

    let mut tap_dance = Vec::with_capacity(usize::from(counts.tap_dance));
    for idx in 0..counts.tap_dance {
        let resp = transport.send_recv(&build_vial_dynamic_get_entry(
            DYNAMIC_VIAL_TAP_DANCE_GET,
            idx,
        ))?;
        tap_dance.push(TapDanceEntry::from_packet(&resp, vial_protocol)?);
    }

    let mut combos = Vec::with_capacity(usize::from(counts.combo));
    for idx in 0..counts.combo {
        let resp =
            transport.send_recv(&build_vial_dynamic_get_entry(DYNAMIC_VIAL_COMBO_GET, idx))?;
        combos.push(ComboEntry::from_packet(&resp, vial_protocol)?);
    }

    let mut key_overrides = Vec::with_capacity(usize::from(counts.key_override));
    for idx in 0..counts.key_override {
        let resp = transport.send_recv(&build_vial_dynamic_get_entry(
            DYNAMIC_VIAL_KEY_OVERRIDE_GET,
            idx,
        ))?;
        key_overrides.push(KeyOverrideEntry::from_packet(&resp, vial_protocol)?);
    }

    let mut alt_repeat_keys = Vec::with_capacity(usize::from(counts.alt_repeat_key));
    for idx in 0..counts.alt_repeat_key {
        let resp = transport.send_recv(&build_vial_dynamic_get_entry(
            DYNAMIC_VIAL_ALT_REPEAT_KEY_GET,
            idx,
        ))?;
        alt_repeat_keys.push(AltRepeatKeyEntry::from_packet(&resp, vial_protocol)?);
    }

    Ok(DynamicReadState {
        counts,
        tap_dance,
        combos,
        key_overrides,
        alt_repeat_keys,
    })
}

pub(super) struct MacroReadState {
    pub(super) count: u8,
    pub(super) memory: u16,
    pub(super) used_bytes: usize,
    pub(super) macros: Vec<Vec<MacroAction>>,
}

pub(super) fn read_macros_from_transport<T: HidTransport>(
    transport: &mut T,
    macro_protocol: u32,
) -> Result<MacroReadState, VialError> {
    let count_resp = transport.send_recv(&build_via_macro_get_count())?;
    check_via_reply(&count_resp, CMD_VIA_MACRO_GET_COUNT)?;
    let macro_count = parse_via_macro_count(&count_resp);

    let size_resp = transport.send_recv(&build_via_macro_get_buffer_size())?;
    check_via_reply(&size_resp, CMD_VIA_MACRO_GET_BUFFER_SIZE)?;
    let macro_memory = parse_via_macro_buffer_size(&size_resp);
    if usize::from(macro_memory) > MAX_MACRO_BUFFER_BYTES {
        return Err(VialError::Protocol(format!(
            "Macro buffer size ({macro_memory} bytes) exceeds VIA 16-bit offset limit"
        )));
    }

    if macro_count == 0 || macro_memory == 0 {
        return Ok(MacroReadState {
            count: macro_count,
            memory: macro_memory,
            used_bytes: 0,
            macros: Vec::new(),
        });
    }

    let total_mem = usize::from(macro_memory);
    let mut raw_buf = Vec::with_capacity(total_mem.min(4096));
    let mut offset = 0usize;
    let mut nul_count = 0usize;

    while offset < total_mem {
        let chunk_len = (total_mem - offset).min(BUFFER_FETCH_CHUNK);
        let resp =
            transport.send_recv(&build_via_macro_get_buffer(offset as u16, chunk_len as u8))?;
        check_via_reply(&resp, CMD_VIA_MACRO_GET_BUFFER)?;
        let chunk = parse_via_macro_chunk(&resp, chunk_len)?;
        nul_count += chunk.iter().filter(|&&b| b == 0x00).count();
        raw_buf.extend_from_slice(chunk);
        offset += chunk_len;

        // Matching vial-gui: stop early once all macro slot terminators have been received.
        if nul_count >= usize::from(macro_count) {
            break;
        }
    }

    let (macros, used_bytes) =
        deserialize_macros(&raw_buf, usize::from(macro_count), macro_protocol);
    Ok(MacroReadState {
        count: macro_count,
        memory: macro_memory,
        used_bytes,
        macros,
    })
}

fn parse_layout_options(definition: &Value) -> Vec<LayoutOption> {
    let Some(labels) = definition
        .get("layouts")
        .and_then(|l| l.get("labels"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in labels {
        match item {
            Value::String(name) => out.push(LayoutOption {
                index: out.len(),
                name: name.clone(),
                choices: vec!["Off".to_string(), "On".to_string()],
            }),
            Value::Array(arr) if arr.len() >= 3 => {
                let name = arr[0].as_str().unwrap_or("Option").to_string();
                let choices: Vec<String> = arr[1..]
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                if choices.len() >= 2 {
                    out.push(LayoutOption {
                        index: out.len(),
                        name,
                        choices,
                    });
                }
            }
            _ => {}
        }
    }
    out
}
