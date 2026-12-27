use std::io::{self, Cursor, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::VialError;
use crate::keycodes::{decode_keycode, KeycodeLabel};
use crate::kle::{parse_kle_keymap, KeyGeometry};
use crate::protocol::{
    build_via_get_layer_count, build_via_get_layout_options, build_via_get_protocol_version,
    build_via_keymap_get_buffer, build_vial_get_definition, build_vial_get_encoder,
    build_vial_get_keyboard_id, build_vial_get_size, build_vial_get_unlock_status,
    parse_via_keymap_chunk, parse_via_layer_count, parse_via_layout_options,
    parse_via_protocol_version, parse_vial_encoder, parse_vial_keyboard_id, parse_vial_size,
    parse_vial_unlock_status, BUFFER_FETCH_CHUNK, MAX_DECOMPRESSED_DEFINITION_BYTES,
    MAX_DEFINITION_BYTES, MAX_KEYMAP_BYTES, MAX_LAYERS, MAX_MATRIX_DIM, MSG_LEN,
};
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

/// Reads all metadata, layout geometry, keymap, encoders, and lock state from a keyboard.
///
/// This function is **100% read-only**: it never sends any command that modifies EEPROM or settings.
pub fn inspect_keyboard<T: HidTransport>(transport: &mut T) -> Result<KeyboardSnapshot, VialError> {
    // 1. Handshake: VIA protocol version + Vial protocol version & UID
    let via_resp = transport.send_recv(&build_via_get_protocol_version())?;
    let via_protocol = parse_via_protocol_version(&via_resp);

    let id_resp = transport.send_recv(&build_vial_get_keyboard_id())?;
    let (vial_protocol, uid_num) = parse_vial_keyboard_id(&id_resp);
    let keyboard_uid = format!("0x{uid_num:016X}");

    // 2. Download compressed keyboard definition with strict size cap
    let size_resp = transport.send_recv(&build_vial_get_size())?;
    let total_size = parse_vial_size(&size_resp) as usize;
    if total_size > MAX_DEFINITION_BYTES {
        return Err(VialError::DefinitionTooLarge {
            actual: total_size,
            limit: MAX_DEFINITION_BYTES,
        });
    }

    let mut compressed = Vec::with_capacity(total_size);
    let mut block: u32 = 0;
    let mut remaining = total_size;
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
    let definition: Value = serde_json::from_slice(&decompressed)?;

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
                row_keys.push(decode_keycode(code));
            }
            layer_rows.push(row_keys);
        }
        keymap.push(layer_rows);
    }

    // 6. Read encoder bindings for every layer and encoder
    let mut encoders = Vec::with_capacity(layers);
    for layer in 0..layers {
        let mut layer_encoders = Vec::with_capacity(encoder_indices.len());
        for &enc_idx in &encoder_indices {
            let resp = transport.send_recv(&build_vial_get_encoder(layer as u8, enc_idx))?;
            let (cw, ccw) = parse_vial_encoder(&resp);
            layer_encoders.push(EncoderBinding {
                encoder_index: enc_idx,
                clockwise: decode_keycode(cw),
                counter_clockwise: decode_keycode(ccw),
            });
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

    // 8. Read Vial security unlock status
    let unlock_resp = transport.send_recv(&build_vial_get_unlock_status())?;
    let unlock = parse_vial_unlock_status(&unlock_resp);

    Ok(KeyboardSnapshot {
        name,
        via_protocol,
        vial_protocol,
        keyboard_uid,
        rows: rows as u8,
        cols: cols as u8,
        layers: layers as u8,
        unlocked: unlock.unlocked,
        unlock_in_progress: unlock.unlock_in_progress,
        unlock_keys: unlock.unlock_keys,
        definition_bytes: total_size,
        layout_options_value,
        layout_options,
        keys,
        keymap,
        encoders,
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
    }
}
