use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Cursor, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dynamic::{
    parse_dynamic_counts, AltRepeatKeyEntry, ComboEntry, DynamicCounts, KeyOverrideEntry,
    TapDanceEntry,
};
use crate::error::VialError;
use crate::keycodes::{decode_keycode_for_protocol, KeycodeLabel};
use crate::kle::{parse_kle_keymap, KeyGeometry};
use crate::lighting::{
    qmk_rgblight_effects, vialrgb_effects_from_ids, BacklightState, LightingState, LightingUpdate,
    RgblightState, VialRgbState,
};
use crate::macros::{
    deserialize_macros, measure_macros as measure_macro_list, normalize_macros_labels,
    serialize_macros, MacroAction, MacroMeasureResult, MacroSaveResult,
};
use crate::protocol::{
    build_via_get_layer_count, build_via_get_layout_options, build_via_get_matrix_state,
    build_via_get_protocol_version, build_via_keymap_get_buffer, build_via_lighting_get_value,
    build_via_lighting_save, build_via_lighting_set_u8, build_via_macro_get_buffer,
    build_via_macro_get_buffer_size, build_via_macro_get_count, build_via_macro_set_buffer,
    build_via_rgblight_set_color, build_via_set_keycode, build_via_set_layout_options,
    build_vial_dynamic_get_counts, build_vial_dynamic_get_entry, build_vial_dynamic_set_entry,
    build_vial_get_definition, build_vial_get_encoder, build_vial_get_keyboard_id,
    build_vial_get_size, build_vial_get_unlock_status, build_vial_lock,
    build_vial_qmk_settings_get, build_vial_qmk_settings_query, build_vial_qmk_settings_reset,
    build_vial_qmk_settings_set, build_vial_set_encoder, build_vial_unlock_poll,
    build_vial_unlock_start, build_vialrgb_get_supported, build_vialrgb_set_mode,
    parse_via_keymap_chunk, parse_via_layer_count, parse_via_layout_options,
    parse_via_macro_buffer_size, parse_via_macro_chunk, parse_via_macro_count,
    parse_via_matrix_state, parse_via_protocol_version, parse_vial_encoder, parse_vial_keyboard_id,
    parse_vial_size, parse_vial_unlock_poll, parse_vial_unlock_status, UnlockPollResult,
    BUFFER_FETCH_CHUNK, DYNAMIC_VIAL_ALT_REPEAT_KEY_GET, DYNAMIC_VIAL_ALT_REPEAT_KEY_SET,
    DYNAMIC_VIAL_COMBO_GET, DYNAMIC_VIAL_COMBO_SET, DYNAMIC_VIAL_KEY_OVERRIDE_GET,
    DYNAMIC_VIAL_KEY_OVERRIDE_SET, DYNAMIC_VIAL_TAP_DANCE_GET, DYNAMIC_VIAL_TAP_DANCE_SET,
    MAX_DECOMPRESSED_DEFINITION_BYTES, MAX_DEFINITION_BYTES, MAX_KEYMAP_BYTES, MAX_LAYERS,
    MAX_MACRO_BUFFER_BYTES, MAX_MATRIX_DIM, MSG_LEN, QMK_BACKLIGHT_BRIGHTNESS,
    QMK_BACKLIGHT_EFFECT, QMK_RGBLIGHT_BRIGHTNESS, QMK_RGBLIGHT_COLOR, QMK_RGBLIGHT_EFFECT,
    QMK_RGBLIGHT_EFFECT_SPEED, VIALRGB_GET_INFO, VIALRGB_GET_MODE, VIAL_PROTOCOL_DYNAMIC,
    VIAL_PROTOCOL_QMK_SETTINGS,
};
use crate::qmk_settings::{decode_qsid_value, encode_qsid_value, qsid_width};
use crate::transport::HidTransport;

/// Optional physical layout choice defined in `vial.json` (for example ANSI vs. ISO Enter).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LayoutOption {
    pub index: usize,
    pub name: String,
    pub choices: Vec<String>,
}

/// One rotary encoder's bindings on a specific layer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EncoderBinding {
    pub encoder_index: u8,
    pub clockwise: KeycodeLabel,
    pub counter_clockwise: KeycodeLabel,
}

/// Complete read-only snapshot of a connected (or virtual) Vial keyboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardSnapshot {
    pub name: String,
    pub via_protocol: u16,
    pub vial_protocol: u32,
    /// Hex-encoded 64-bit Vial keyboard UID (safe for JSON/JavaScript consumers).
    pub keyboard_uid: String,
    pub rows: u8,
    pub cols: u8,
    pub layers: u8,
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub unlock_keys: Vec<(u8, u8)>,
    pub definition_bytes: usize,
    pub layout_options_value: Option<u32>,
    pub layout_options: Vec<LayoutOption>,
    pub keys: Vec<KeyGeometry>,
    /// Keymap indexed as `keymap[layer][row][col]`.
    pub keymap: Vec<Vec<Vec<KeycodeLabel>>>,
    /// Encoder bindings indexed as `encoders[layer][encoder_index]`.
    pub encoders: Vec<Vec<EncoderBinding>>,
    /// Number of dynamic macro slots reported by firmware (`0` if unsupported).
    pub macro_count: u8,
    /// Total EEPROM bytes reserved for macros (`0` if unsupported).
    pub macro_memory: u16,
    /// Total bytes currently used by all macros including NUL separators.
    pub macro_used_bytes: usize,
    /// Decoded macros indexed as `macros[slot_index]`.
    pub macros: Vec<Vec<MacroAction>>,
    /// Dynamic entry slot counts reported by firmware (Tap Dance, Combos, Key Overrides, Alt Repeat Key).
    #[serde(default)]
    pub tap_dance_count: u8,
    #[serde(default)]
    pub combo_count: u8,
    #[serde(default)]
    pub key_override_count: u8,
    #[serde(default)]
    pub alt_repeat_key_count: u8,
    #[serde(default)]
    pub tap_dance: Vec<TapDanceEntry>,
    #[serde(default)]
    pub combos: Vec<ComboEntry>,
    #[serde(default)]
    pub key_overrides: Vec<KeyOverrideEntry>,
    #[serde(default)]
    pub alt_repeat_keys: Vec<AltRepeatKeyEntry>,
    #[serde(default)]
    pub lighting: LightingState,
    #[serde(default)]
    pub supported_qmk_settings: Vec<u16>,
    #[serde(default)]
    pub qmk_settings: BTreeMap<u16, u32>,
    /// True when the layout was loaded from a local VIA `.json` file instead of keyboard flash.
    #[serde(default)]
    pub is_sideloaded: bool,
}

/// Writer that refuses to grow past a fixed byte cap (guards against malformed compressed streams).
struct BoundedWriter {
    buf: Vec<u8>,
    limit: usize,
}

impl BoundedWriter {
    fn new(limit: usize) -> Self {
        Self {
            buf: Vec::new(),
            limit,
        }
    }
}

impl Write for BoundedWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let next_len = self.buf.len().saturating_add(data.len());
        if next_len > self.limit {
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
const XZ_MAGIC: [u8; 6] = [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00];

/// Decompresses either an `.xz` stream (used by real `vial-qmk` firmware) or a raw `.lzma` stream,
/// matching Python's `lzma.decompress()` default `FORMAT_AUTO` behavior.
fn decompress_definition(compressed: &[u8]) -> Result<Vec<u8>, VialError> {
    decompress_definition_with_limit(compressed, MAX_DECOMPRESSED_DEFINITION_BYTES)
}

fn decompress_definition_with_limit(compressed: &[u8], limit: usize) -> Result<Vec<u8>, VialError> {
    let mut reader = Cursor::new(compressed);
    let mut writer = BoundedWriter::new(limit);
    let result = if compressed.starts_with(&XZ_MAGIC) {
        lzma_rs::xz_decompress(&mut reader, &mut writer)
    } else {
        lzma_rs::lzma_decompress(&mut reader, &mut writer)
    };

    result.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("safety limit") {
            VialError::DefinitionTooLarge {
                actual: limit.saturating_add(1),
                limit,
            }
        } else {
            VialError::Decompression(msg)
        }
    })?;
    Ok(writer.buf)
}

/// Loads and validates a local VIA keyboard definition `.json` file with a strict 4 MiB cap.
pub fn load_sideload_json_file(path: &Path) -> Result<Value, VialError> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if meta.len() > MAX_DECOMPRESSED_DEFINITION_BYTES as u64 {
        return Err(VialError::DefinitionTooLarge {
            actual: meta.len() as usize,
            limit: MAX_DECOMPRESSED_DEFINITION_BYTES,
        });
    }

    let mut bytes = Vec::new();
    file.take(MAX_DECOMPRESSED_DEFINITION_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_DECOMPRESSED_DEFINITION_BYTES {
        return Err(VialError::DefinitionTooLarge {
            actual: bytes.len(),
            limit: MAX_DECOMPRESSED_DEFINITION_BYTES,
        });
    }

    let val: Value = serde_json::from_slice(&bytes)?;
    if !val.is_object() {
        return Err(VialError::InvalidLayout(
            "VIA sideload JSON must be a JSON object.".into(),
        ));
    }
    Ok(val)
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
    let via_protocol = parse_via_protocol_version(&via_resp);

    let is_sideloaded = sideload_definition.is_some();
    let (vial_protocol, keyboard_uid, total_size, definition) =
        if let Some(def) = sideload_definition {
            (0u32, "0x0000000000000000".to_string(), 0usize, def)
        } else {
            let id_resp = transport.send_recv(&build_vial_get_keyboard_id())?;
            let (vp, uid_num) = parse_vial_keyboard_id(&id_resp);
            let uid_str = format!("0x{uid_num:016X}");

            // 2. Download compressed keyboard definition with strict size cap
            let size_resp = transport.send_recv(&build_vial_get_size())?;
            let size = parse_vial_size(&size_resp) as usize;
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
                block = block.checked_add(1).ok_or_else(|| {
                    VialError::Protocol("Definition block counter overflow".into())
                })?;
            }

            // 3. Decompress XZ or LZMA payload with a strict output cap and parse JSON
            let decompressed = decompress_definition(&compressed)?;
            let def: Value = serde_json::from_slice(&decompressed)?;
            (vp, uid_str, size, def)
        };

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

    // 5. Read layer count and full keymap buffer (big-endian u16 per key)
    let layer_resp = transport.send_recv(&build_via_get_layer_count())?;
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
                row_keys.push(decode_keycode_for_protocol(code, vial_protocol));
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
                    clockwise: decode_keycode_for_protocol(raw.clockwise, vial_protocol),
                    counter_clockwise: decode_keycode_for_protocol(
                        raw.counter_clockwise,
                        vial_protocol,
                    ),
                });
            }
        }
        encoders.push(layer_encoders);
    }

    // 7. Read current layout options bitfield (only if the keyboard defines options)
    let layout_options_value = if !layout_options.is_empty() {
        let resp = transport.send_recv(&build_via_get_layout_options())?;
        Some(parse_via_layout_options(&resp))
    } else {
        None
    };

    // 8. Read macro metadata and macro buffer (stops early once all NUL terminators are read)
    let macro_state = read_macros_from_transport(transport, vial_protocol)?;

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
    })
}

fn read_qmk_settings_from_transport<T: HidTransport>(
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
        let mut next_cur = cur;
        let mut saw_end = false;
        for pair in resp.as_chunks::<2>().0 {
            let qsid = u16::from_le_bytes([pair[0], pair[1]]);
            if qsid == 0xFFFF {
                saw_end = true;
                break;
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
    let kind = definition
        .get("lighting")
        .and_then(Value::as_str)
        .unwrap_or("");

    let has_backlight = matches!(kind, "qmk_backlight" | "qmk_backlight_rgblight");
    let has_rgblight = matches!(kind, "qmk_rgblight" | "qmk_backlight_rgblight");
    let has_vialrgb = kind == "vialrgb";

    let backlight = if has_backlight {
        let br = transport.send_recv(&build_via_lighting_get_value(QMK_BACKLIGHT_BRIGHTNESS))?;
        let ef = transport.send_recv(&build_via_lighting_get_value(QMK_BACKLIGHT_EFFECT))?;
        Some(BacklightState {
            brightness: br[2],
            breathing: ef[2] != 0,
        })
    } else {
        None
    };

    let rgblight = if has_rgblight {
        let br = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_BRIGHTNESS))?;
        let ef = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_EFFECT))?;
        let sp = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_EFFECT_SPEED))?;
        let co = transport.send_recv(&build_via_lighting_get_value(QMK_RGBLIGHT_COLOR))?;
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
    let counts = parse_dynamic_counts(&counts_resp);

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

struct MacroReadState {
    count: u8,
    memory: u16,
    used_bytes: usize,
    macros: Vec<Vec<MacroAction>>,
}

fn read_macros_from_transport<T: HidTransport>(
    transport: &mut T,
    vial_protocol: u32,
) -> Result<MacroReadState, VialError> {
    let count_resp = transport.send_recv(&build_via_macro_get_count())?;
    let macro_count = parse_via_macro_count(&count_resp);

    let size_resp = transport.send_recv(&build_via_macro_get_buffer_size())?;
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
        let chunk = parse_via_macro_chunk(&resp, chunk_len)?;
        nul_count += chunk.iter().filter(|&&b| b == 0x00).count();
        raw_buf.extend_from_slice(chunk);
        offset += chunk_len;

        // Matching vial-gui: stop early once all macro slot terminators have been received.
        if nul_count > usize::from(macro_count) {
            break;
        }
    }

    let (macros, used_bytes) =
        deserialize_macros(&raw_buf, usize::from(macro_count), vial_protocol);
    Ok(MacroReadState {
        count: macro_count,
        memory: macro_memory,
        used_bytes,
        macros,
    })
}

/// Stateful Vial keyboard session holding the active HID transport and cached snapshot.
pub struct VialKeyboard<T: HidTransport> {
    transport: T,
    snapshot: KeyboardSnapshot,
    sideload_definition: Option<Value>,
}

impl<T: HidTransport> VialKeyboard<T> {
    /// Opens a keyboard session and performs an initial read-only inspection.
    pub fn open(mut transport: T) -> Result<Self, VialError> {
        let snapshot = inspect_keyboard(&mut transport)?;
        Ok(Self {
            transport,
            snapshot,
            sideload_definition: None,
        })
    }

    /// Opens a keyboard session using a sideloaded VIA `.json` layout definition.
    pub fn open_with_sideload(mut transport: T, definition: Value) -> Result<Self, VialError> {
        let snapshot = inspect_keyboard_with_sideload(&mut transport, Some(definition.clone()))?;
        Ok(Self {
            transport,
            snapshot,
            sideload_definition: Some(definition),
        })
    }

    /// Returns the latest cached snapshot.
    pub fn snapshot(&self) -> &KeyboardSnapshot {
        &self.snapshot
    }

    /// Grants mutable access to the underlying transport (useful for mock testing).
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Re-reads the full keyboard snapshot from the device.
    pub fn reload(&mut self) -> Result<&KeyboardSnapshot, VialError> {
        self.snapshot =
            inspect_keyboard_with_sideload(&mut self.transport, self.sideload_definition.clone())?;
        Ok(&self.snapshot)
    }

    /// Parses `snapshot.keyboard_uid` (`"0x..."`) as a 64-bit integer.
    pub fn keyboard_uid_u64(&self) -> Result<u64, VialError> {
        let trimmed = self
            .snapshot
            .keyboard_uid
            .strip_prefix("0x")
            .or_else(|| self.snapshot.keyboard_uid.strip_prefix("0X"))
            .unwrap_or(&self.snapshot.keyboard_uid);
        u64::from_str_radix(trimmed, 16).map_err(|_| {
            VialError::Protocol(format!(
                "Invalid keyboard UID format: {}",
                self.snapshot.keyboard_uid
            ))
        })
    }

    /// Writes a 16-bit keycode at `(layer, row, col)` and updates the cached snapshot.
    pub fn set_keycode(
        &mut self,
        layer: u8,
        row: u8,
        col: u8,
        keycode: u16,
    ) -> Result<KeycodeLabel, VialError> {
        if layer >= self.snapshot.layers || row >= self.snapshot.rows || col >= self.snapshot.cols {
            return Err(VialError::Protocol(format!(
                "Key position ({layer}, {row}, {col}) is out of bounds ({} layers, {}x{})",
                self.snapshot.layers, self.snapshot.rows, self.snapshot.cols
            )));
        }

        self.transport
            .send_recv(&build_via_set_keycode(layer, row, col, keycode))?;
        let label = decode_keycode_for_protocol(keycode, self.snapshot.vial_protocol);
        self.snapshot.keymap[layer as usize][row as usize][col as usize] = label.clone();
        Ok(label)
    }

    /// Writes one rotary encoder direction (`dir`: `0 = CCW`, `1 = CW`) and updates the cache.
    pub fn set_encoder(
        &mut self,
        layer: u8,
        encoder_index: u8,
        dir: u8,
        keycode: u16,
    ) -> Result<EncoderBinding, VialError> {
        if layer >= self.snapshot.layers {
            return Err(VialError::Protocol(format!(
                "Encoder layer {layer} is out of bounds ({})",
                self.snapshot.layers
            )));
        }
        if dir > 1 {
            return Err(VialError::Protocol(format!(
                "Encoder direction must be 0 (CCW) or 1 (CW), got {dir}"
            )));
        }

        let binding_pos = self.snapshot.encoders[layer as usize]
            .iter()
            .position(|e| e.encoder_index == encoder_index)
            .ok_or_else(|| {
                VialError::Protocol(format!(
                    "Encoder index {encoder_index} does not exist on this keyboard"
                ))
            })?;

        self.transport
            .send_recv(&build_vial_set_encoder(layer, encoder_index, dir, keycode))?;
        let label = decode_keycode_for_protocol(keycode, self.snapshot.vial_protocol);
        let binding = &mut self.snapshot.encoders[layer as usize][binding_pos];
        if dir == 0 {
            binding.counter_clockwise = label;
        } else {
            binding.clockwise = label;
        }
        Ok(binding.clone())
    }

    /// Writes the packed physical layout options bitfield and updates the cache.
    pub fn set_layout_options(&mut self, value: u32) -> Result<u32, VialError> {
        self.transport
            .send_recv(&build_via_set_layout_options(value))?;
        self.snapshot.layout_options_value = Some(value);
        Ok(value)
    }

    /// Measures how many bytes a draft macro list would consume on the connected keyboard.
    pub fn measure_macros(
        &self,
        macros: &[Vec<MacroAction>],
    ) -> Result<MacroMeasureResult, VialError> {
        measure_macro_list(
            macros,
            usize::from(self.snapshot.macro_count),
            usize::from(self.snapshot.macro_memory),
            self.snapshot.vial_protocol,
        )
    }

    /// Re-reads only the macro slots from the keyboard without re-downloading its definition.
    pub fn reload_macros(&mut self) -> Result<MacroSaveResult, VialError> {
        let state = read_macros_from_transport(&mut self.transport, self.snapshot.vial_protocol)?;
        self.snapshot.macro_count = state.count;
        self.snapshot.macro_memory = state.memory;
        self.snapshot.macro_used_bytes = state.used_bytes;
        self.snapshot.macros = state.macros.clone();
        Ok(MacroSaveResult {
            used_bytes: state.used_bytes,
            total_bytes: usize::from(state.memory),
            macros: state.macros,
        })
    }

    /// Serializes and writes all macro slots to the keyboard (requires the keyboard to be unlocked).
    pub fn set_macros(
        &mut self,
        macros: Vec<Vec<MacroAction>>,
    ) -> Result<MacroSaveResult, VialError> {
        if self.snapshot.macro_count == 0 || self.snapshot.macro_memory == 0 {
            return Err(VialError::Unsupported(
                "This keyboard does not report any macro storage.".into(),
            ));
        }
        if !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Keyboard must be unlocked before saving macros.".into(),
            ));
        }

        let macro_count = usize::from(self.snapshot.macro_count);
        let total_bytes = usize::from(self.snapshot.macro_memory);
        let payload = serialize_macros(&macros, macro_count, self.snapshot.vial_protocol)?;
        if payload.len() > total_bytes {
            return Err(VialError::Protocol(format!(
                "Macros require {} bytes, which exceeds this keyboard's limit of {total_bytes} bytes.",
                payload.len()
            )));
        }

        let mut offset = 0usize;
        while offset < payload.len() {
            let end = (offset + BUFFER_FETCH_CHUNK).min(payload.len());
            let pkt = build_via_macro_set_buffer(offset as u16, &payload[offset..end])?;
            self.transport.send_recv(&pkt)?;
            offset = end;
        }

        let normalized = normalize_macros_labels(&macros, self.snapshot.vial_protocol);
        self.snapshot.macro_used_bytes = payload.len();
        self.snapshot.macros = normalized.clone();

        Ok(MacroSaveResult {
            used_bytes: payload.len(),
            total_bytes,
            macros: normalized,
        })
    }

    /// Writes one Tap Dance entry (`idx`) and updates the cached snapshot.
    pub fn set_tap_dance(
        &mut self,
        idx: u8,
        entry: TapDanceEntry,
    ) -> Result<TapDanceEntry, VialError> {
        if idx >= self.snapshot.tap_dance_count {
            return Err(VialError::Protocol(format!(
                "Tap Dance index {idx} is out of bounds ({})",
                self.snapshot.tap_dance_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Tap Dance.".into(),
            ));
        }
        let pkt =
            build_vial_dynamic_set_entry(DYNAMIC_VIAL_TAP_DANCE_SET, idx, &normalized.to_bytes())?;
        self.transport.send_recv(&pkt)?;
        self.snapshot.tap_dance[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Combo entry (`idx`) and updates the cached snapshot.
    pub fn set_combo(&mut self, idx: u8, entry: ComboEntry) -> Result<ComboEntry, VialError> {
        if idx >= self.snapshot.combo_count {
            return Err(VialError::Protocol(format!(
                "Combo index {idx} is out of bounds ({})",
                self.snapshot.combo_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Combo.".into(),
            ));
        }
        let pkt =
            build_vial_dynamic_set_entry(DYNAMIC_VIAL_COMBO_SET, idx, &normalized.to_bytes())?;
        self.transport.send_recv(&pkt)?;
        self.snapshot.combos[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Key Override entry (`idx`) and updates the cached snapshot.
    pub fn set_key_override(
        &mut self,
        idx: u8,
        entry: KeyOverrideEntry,
    ) -> Result<KeyOverrideEntry, VialError> {
        if idx >= self.snapshot.key_override_count {
            return Err(VialError::Protocol(format!(
                "Key Override index {idx} is out of bounds ({})",
                self.snapshot.key_override_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Key Override.".into(),
            ));
        }
        let pkt = build_vial_dynamic_set_entry(
            DYNAMIC_VIAL_KEY_OVERRIDE_SET,
            idx,
            &normalized.to_bytes(),
        )?;
        self.transport.send_recv(&pkt)?;
        self.snapshot.key_overrides[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Alt Repeat Key entry (`idx`) and updates the cached snapshot.
    pub fn set_alt_repeat_key(
        &mut self,
        idx: u8,
        entry: AltRepeatKeyEntry,
    ) -> Result<AltRepeatKeyEntry, VialError> {
        if idx >= self.snapshot.alt_repeat_key_count {
            return Err(VialError::Protocol(format!(
                "Alt Repeat Key index {idx} is out of bounds ({})",
                self.snapshot.alt_repeat_key_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside an Alt Repeat Key.".into(),
            ));
        }
        let pkt = build_vial_dynamic_set_entry(
            DYNAMIC_VIAL_ALT_REPEAT_KEY_SET,
            idx,
            &normalized.to_bytes(),
        )?;
        self.transport.send_recv(&pkt)?;
        self.snapshot.alt_repeat_keys[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Applies one live lighting setting update and returns the updated lighting state.
    pub fn set_lighting(&mut self, update: LightingUpdate) -> Result<LightingState, VialError> {
        match update {
            LightingUpdate::BacklightBrightness { value } => {
                let bl = self.snapshot.lighting.backlight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK Backlight is not available.".into())
                })?;
                self.transport
                    .send_recv(&build_via_lighting_set_u8(QMK_BACKLIGHT_BRIGHTNESS, value))?;
                bl.brightness = value;
            }
            LightingUpdate::BacklightBreathing { enabled } => {
                let bl = self.snapshot.lighting.backlight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK Backlight is not available.".into())
                })?;
                self.transport.send_recv(&build_via_lighting_set_u8(
                    QMK_BACKLIGHT_EFFECT,
                    u8::from(enabled),
                ))?;
                bl.breathing = enabled;
            }
            LightingUpdate::RgblightBrightness { value } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                self.transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_BRIGHTNESS, value))?;
                rgb.brightness = value;
            }
            LightingUpdate::RgblightEffect { effect } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                self.transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_EFFECT, effect))?;
                rgb.effect = effect;
            }
            LightingUpdate::RgblightSpeed { value } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                self.transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_EFFECT_SPEED, value))?;
                rgb.speed = value;
            }
            LightingUpdate::RgblightColor { hue, sat, val } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                self.transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_BRIGHTNESS, val))?;
                self.transport
                    .send_recv(&build_via_rgblight_set_color(hue, sat))?;
                rgb.brightness = val;
                rgb.hue = hue;
                rgb.sat = sat;
            }
            LightingUpdate::VialRgbMode { mode } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                self.transport.send_recv(&build_vialrgb_set_mode(
                    mode, vrgb.speed, vrgb.hue, vrgb.sat, vrgb.val,
                ))?;
                vrgb.mode = mode;
            }
            LightingUpdate::VialRgbSpeed { value } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                self.transport.send_recv(&build_vialrgb_set_mode(
                    vrgb.mode, value, vrgb.hue, vrgb.sat, vrgb.val,
                ))?;
                vrgb.speed = value;
            }
            LightingUpdate::VialRgbColor { hue, sat, val } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                let clamped_val = val.min(vrgb.maximum_brightness);
                self.transport.send_recv(&build_vialrgb_set_mode(
                    vrgb.mode,
                    vrgb.speed,
                    hue,
                    sat,
                    clamped_val,
                ))?;
                vrgb.hue = hue;
                vrgb.sat = sat;
                vrgb.val = clamped_val;
            }
        }
        Ok(self.snapshot.lighting.clone())
    }

    /// Saves current lighting settings to keyboard EEPROM.
    pub fn save_lighting(&mut self) -> Result<(), VialError> {
        self.transport.send_recv(&build_via_lighting_save())?;
        Ok(())
    }

    /// Writes one QMK Setting (`qsid`) to the keyboard and updates the cached snapshot.
    pub fn set_qmk_setting(&mut self, qsid: u16, value: u32) -> Result<u32, VialError> {
        let encoded = encode_qsid_value(qsid, value)?;
        let pkt = build_vial_qmk_settings_set(qsid, &encoded)?;
        let resp = self.transport.send_recv(&pkt)?;
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard rejected QMK setting {qsid} (status {})",
                resp[0]
            )));
        }
        self.snapshot.qmk_settings.insert(qsid, value);
        Ok(value)
    }

    /// Resets all QMK Settings to firmware defaults and reloads their current values.
    pub fn reset_qmk_settings(&mut self) -> Result<BTreeMap<u16, u32>, VialError> {
        self.transport.send_recv(&build_vial_qmk_settings_reset())?;
        let (supported, values) =
            read_qmk_settings_from_transport(&mut self.transport, self.snapshot.vial_protocol)?;
        self.snapshot.supported_qmk_settings = supported;
        self.snapshot.qmk_settings = values.clone();
        Ok(values)
    }

    /// Begins the Vial security unlock sequence and returns the first poll status.
    pub fn unlock_start(&mut self) -> Result<UnlockPollResult, VialError> {
        self.transport.send_recv(&build_vial_unlock_start())?;
        self.unlock_poll()
    }

    /// Polls the Vial security unlock countdown and updates cached lock flags.
    pub fn unlock_poll(&mut self) -> Result<UnlockPollResult, VialError> {
        let resp = self.transport.send_recv(&build_vial_unlock_poll())?;
        let poll = parse_vial_unlock_poll(&resp);
        self.snapshot.unlocked = poll.unlocked;
        self.snapshot.unlock_in_progress = poll.unlock_in_progress;
        Ok(poll)
    }

    /// Re-locks the keyboard immediately and updates cached lock flags.
    pub fn lock(&mut self) -> Result<(), VialError> {
        self.transport.send_recv(&build_vial_lock())?;
        self.snapshot.unlocked = false;
        self.snapshot.unlock_in_progress = false;
        Ok(())
    }

    /// Reads the live switch matrix (`rows x cols` booleans) from the keyboard.
    ///
    /// Supports both VIA v9 (single packet starting at byte 2) and VIA v12+ (chunked at byte 3).
    pub fn poll_matrix(&mut self) -> Result<Vec<Vec<bool>>, VialError> {
        let total_rows = self.snapshot.rows as usize;
        let cols = self.snapshot.cols as usize;
        let row_bytes = cols.div_ceil(8);
        if row_bytes == 0 {
            return Ok(vec![Vec::new(); total_rows]);
        }

        let mut matrix = Vec::with_capacity(total_rows);
        if self.snapshot.via_protocol < 12 {
            // VIA v9 returns as many rows as fit starting at byte 2 in a single packet.
            let max_rows = ((MSG_LEN - 2) / row_bytes).min(total_rows);
            let resp = self.transport.send_recv(&build_via_get_matrix_state(0))?;
            matrix.extend(parse_via_matrix_state(&resp, 2, max_rows, cols));
        } else {
            // VIA v12+ pages rows using byte 2 as row offset and starts data at byte 3.
            let rows_per_packet = (28 / row_bytes).max(1);
            let mut row_offset = 0usize;
            while row_offset < total_rows {
                let take = (total_rows - row_offset).min(rows_per_packet);
                let resp = self
                    .transport
                    .send_recv(&build_via_get_matrix_state(row_offset as u8))?;
                matrix.extend(parse_via_matrix_state(&resp, 3, take, cols));
                row_offset += take;
            }
        }

        // Pad any missing trailing rows so callers always receive exact rows x cols dimensions.
        while matrix.len() < total_rows {
            matrix.push(vec![false; cols]);
        }
        Ok(matrix)
    }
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
    for (idx, item) in labels.iter().enumerate() {
        match item {
            Value::String(name) => out.push(LayoutOption {
                index: idx,
                name: name.clone(),
                choices: vec!["Off".to_string(), "On".to_string()],
            }),
            Value::Array(arr) if !arr.is_empty() => {
                let name = arr[0].as_str().unwrap_or("Option").to_string();
                let choices = arr[1..]
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                out.push(LayoutOption {
                    index: idx,
                    name,
                    choices,
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockVialKeyboard;

    struct OversizedDefinitionTransport;

    impl HidTransport for OversizedDefinitionTransport {
        fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError> {
            let mut resp = [0u8; MSG_LEN];
            match packet[0] {
                0x01 => {
                    resp[0] = 0x01;
                    resp[1..3].copy_from_slice(&9u16.to_be_bytes());
                }
                0xFE if packet[1] == 0x00 => {
                    resp[0..4].copy_from_slice(&6u32.to_le_bytes());
                }
                0xFE if packet[1] == 0x01 => {
                    let too_big = (MAX_DEFINITION_BYTES as u32) + 1;
                    resp[0..4].copy_from_slice(&too_big.to_le_bytes());
                }
                _ => {}
            }
            Ok(resp)
        }
    }

    #[test]
    fn rejects_oversized_definition() {
        let mut transport = OversizedDefinitionTransport;
        let err = inspect_keyboard(&mut transport).expect_err("should reject oversized payload");
        assert!(matches!(err, VialError::DefinitionTooLarge { .. }));
    }

    #[test]
    fn decompresses_both_xz_and_lzma_definitions() {
        let sample = br#"{"name":"Format Test"}"#;

        let mut xz_bytes = Vec::new();
        lzma_rs::xz_compress(&mut Cursor::new(sample), &mut xz_bytes)
            .expect("xz_compress should succeed");
        assert!(xz_bytes.starts_with(&XZ_MAGIC));
        assert_eq!(decompress_definition(&xz_bytes).expect("xz"), sample);

        let mut lzma_bytes = Vec::new();
        lzma_rs::lzma_compress(&mut Cursor::new(sample), &mut lzma_bytes)
            .expect("lzma_compress should succeed");
        assert!(!lzma_bytes.starts_with(&XZ_MAGIC));
        assert_eq!(decompress_definition(&lzma_bytes).expect("lzma"), sample);

        let err = decompress_definition_with_limit(&xz_bytes, 8)
            .expect_err("should reject oversized decompressed payload");
        assert!(matches!(err, VialError::DefinitionTooLarge { .. }));
    }

    #[test]
    fn mock_keyboard_round_trip_succeeds() {
        let mut mock = MockVialKeyboard::new();
        let snap = inspect_keyboard(&mut mock).expect("mock inspect should succeed");

        assert_eq!(snap.name, "Vial-NewUI Virtual 4x5");
        assert_eq!(snap.via_protocol, 9);
        assert_eq!(snap.vial_protocol, 6);
        assert_eq!((snap.rows, snap.cols, snap.layers), (4, 5, 2));
        assert!(!snap.unlocked);
        assert_eq!(snap.unlock_keys, vec![(0, 0), (0, 1)]);
        assert_eq!(snap.layout_options.len(), 1);
        assert_eq!(snap.layout_options_value, Some(0));
        assert!(snap.keys.iter().any(|k| k.layout_option == Some((0, 0))));
        assert!(snap.keys.iter().any(|k| k.layout_option == Some((0, 1))));
        assert_eq!(snap.keymap[0][0][0].qmk_id, "KC_ESC");
        assert_eq!(snap.keymap[0][1][0].qmk_id, "KC_Q");
        assert_eq!(snap.keymap[1][0][0].qmk_id, "KC_F1");
        assert_eq!(snap.encoders[0].len(), 1);
        assert_eq!(snap.encoders[0][0].clockwise.qmk_id, "KC_VOLU");
        assert_eq!(snap.encoders[0][0].counter_clockwise.qmk_id, "KC_VOLD");
        assert_eq!(snap.macro_count, 8);
        assert_eq!(snap.macro_memory, 512);
        assert_eq!(snap.macros.len(), 8);
        assert!(!snap.macros[0].is_empty());
        assert!(!snap.macros[1].is_empty());
        assert!(snap.macros[2].is_empty());
    }

    #[test]
    fn macros_require_unlock_and_persist_after_reload() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");

        let mut draft = kb.snapshot().macros.clone();
        draft[2] = vec![
            MacroAction::Text {
                text: "test!".into(),
            },
            MacroAction::Delay { ms: 250 },
        ];

        // Saving while locked must fail cleanly.
        assert!(kb.set_macros(draft.clone()).is_err());

        // Unlock virtual keyboard and save.
        kb.unlock_start().expect("unlock start");
        for _ in 0..20 {
            if kb.unlock_poll().expect("unlock poll").unlocked {
                break;
            }
        }
        assert!(kb.snapshot().unlocked);

        let measure = kb.measure_macros(&draft).expect("measure macros");
        assert!(measure.fits);
        let saved = kb.set_macros(draft.clone()).expect("save macros");
        assert_eq!(saved.used_bytes, measure.used_bytes);

        let reloaded = kb.reload_macros().expect("reload macros");
        assert_eq!(reloaded.macros[2], draft[2]);
    }

    #[test]
    fn dynamic_entries_edit_and_reload_on_mock() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        assert_eq!(kb.snapshot().tap_dance_count, 4);
        assert_eq!(kb.snapshot().combo_count, 4);
        assert_eq!(kb.snapshot().key_override_count, 4);
        assert_eq!(kb.snapshot().alt_repeat_key_count, 4);

        let mut td = kb.snapshot().tap_dance[1].clone();
        td.on_tap = decode_keycode_for_protocol(0x0004, 6);
        td.tapping_term = 180;
        let saved_td = kb.set_tap_dance(1, td.clone()).expect("set td");
        assert_eq!(saved_td, td);

        let mut combo = kb.snapshot().combos[1].clone();
        combo.key1 = decode_keycode_for_protocol(0x0004, 6);
        combo.key2 = decode_keycode_for_protocol(0x0016, 6);
        combo.output = decode_keycode_for_protocol(0x0028, 6);
        kb.set_combo(1, combo.clone()).expect("set combo");

        // Bootloader reset keycode inside a combo must require unlock.
        let mut bad_combo = combo.clone();
        bad_combo.output = decode_keycode_for_protocol(0x7C00, 6);
        assert!(kb.set_combo(2, bad_combo).is_err());

        kb.reload().expect("reload");
        assert_eq!(kb.snapshot().tap_dance[1].tapping_term, 180);
        assert_eq!(kb.snapshot().combos[1].output.qmk_id, "KC_ENT");
    }

    #[test]
    fn vial_keyboard_edit_unlock_matrix_and_lock_flow() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");

        // Edit keycode, encoder (CCW and CW), and layout options
        let updated = kb.set_keycode(0, 1, 0, 0x0004).expect("set keycode");
        assert_eq!(updated.qmk_id, "KC_A");
        assert_eq!(kb.snapshot().keymap[0][1][0].qmk_id, "KC_A");

        let enc = kb.set_encoder(0, 0, 0, 0x00A8).expect("set ccw encoder");
        assert_eq!(enc.counter_clockwise.qmk_id, "KC_MUTE");
        let enc_cw = kb.set_encoder(0, 0, 1, 0x00AE).expect("set cw encoder");
        assert_eq!(enc_cw.clockwise.qmk_id, "KC_MPLY");

        assert_eq!(kb.set_layout_options(1).expect("set layout opts"), 1);
        assert_eq!(kb.snapshot().layout_options_value, Some(1));

        // Matrix returns all false while locked
        kb.transport_mut()
            .set_matrix_key(1, 2, true)
            .expect("set mock matrix");
        let locked_matrix = kb.poll_matrix().expect("poll locked matrix");
        assert!(!locked_matrix[1][2]);

        // Unlock sequence counts down and unlocks
        let first = kb.unlock_start().expect("unlock start");
        assert!(!first.unlocked);
        assert!(first.unlock_in_progress);

        let mut unlocked = first.unlocked;
        for _ in 0..20 {
            let poll = kb.unlock_poll().expect("unlock poll");
            if poll.unlocked {
                unlocked = true;
                break;
            }
        }
        assert!(unlocked);
        assert!(kb.snapshot().unlocked);

        // Matrix now reflects simulated pressed switch
        let unlocked_matrix = kb.poll_matrix().expect("poll unlocked matrix");
        assert!(unlocked_matrix[1][2]);
        assert!(!unlocked_matrix[0][0]);

        // Re-lock hides matrix again
        kb.lock().expect("lock");
        assert!(!kb.snapshot().unlocked);
        let relocked_matrix = kb.poll_matrix().expect("poll relocked matrix");
        assert!(!relocked_matrix[1][2]);

        // Reload confirms persisted edits in mock transport
        kb.reload().expect("reload");
        assert_eq!(kb.snapshot().keymap[0][1][0].qmk_id, "KC_A");
        assert_eq!(
            kb.snapshot().encoders[0][0].counter_clockwise.qmk_id,
            "KC_MUTE"
        );
        assert_eq!(kb.snapshot().encoders[0][0].clockwise.qmk_id, "KC_MPLY");
        assert_eq!(kb.snapshot().layout_options_value, Some(1));
    }

    #[test]
    fn lighting_and_qmk_settings_round_trip_and_reset_on_mock() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        assert_eq!(kb.snapshot().supported_qmk_settings.len(), 21);

        let lighting = kb
            .set_lighting(LightingUpdate::VialRgbMode { mode: 13 })
            .expect("set rgb mode");
        assert_eq!(lighting.vialrgb.as_ref().unwrap().mode, 13);

        let lighting = kb
            .set_lighting(LightingUpdate::VialRgbSpeed { value: 210 })
            .expect("set rgb speed");
        assert_eq!(lighting.vialrgb.as_ref().unwrap().speed, 210);

        let lighting = kb
            .set_lighting(LightingUpdate::VialRgbColor {
                hue: 42,
                sat: 200,
                val: 160,
            })
            .expect("set rgb color");
        let vrgb = lighting.vialrgb.as_ref().unwrap();
        assert_eq!((vrgb.hue, vrgb.sat, vrgb.val), (42, 200, 160));
        kb.save_lighting().expect("save lighting");

        assert_eq!(kb.set_qmk_setting(7, 240).expect("set tapping term"), 240);

        kb.reload().expect("reload");
        let vrgb_after = kb.snapshot().lighting.vialrgb.as_ref().unwrap();
        assert_eq!(vrgb_after.mode, 13);
        assert_eq!(vrgb_after.speed, 210);
        assert_eq!(
            (vrgb_after.hue, vrgb_after.sat, vrgb_after.val),
            (42, 200, 160)
        );
        assert_eq!(kb.snapshot().qmk_settings.get(&7).copied(), Some(240));

        let reset = kb.reset_qmk_settings().expect("reset qmk settings");
        assert_eq!(reset.get(&7).copied(), Some(200));
    }
}
