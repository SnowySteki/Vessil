//! Vial / VIA macro serialization, deserialization, `.vil` conversion, and recorder optimization.
//!
//! Macro bytecode format (verified against `vial-kb/vial-gui`):
//! - Macros are stored in one shared EEPROM buffer as NUL-separated (`0x00`) sequences.
//! - Protocol v1 (`vial_protocol < 2`): `[0x01|0x02|0x03, kc]` for 8-bit tap/down/up.
//! - Protocol v2+ (`vial_protocol >= 2`): prefixed with `SS_QMK_PREFIX` (`0x01`):
//!   - `[0x01, 0x01|0x02|0x03, kc]` for 8-bit tap/down/up.
//!   - `[0x01, 0x04, (ms % 255) + 1, (ms / 255) + 1]` for millisecond delays (avoids `0x00`).
//!   - `[0x01, 0x05|0x06|0x07, lo, hi]` (little-endian) for 16-bit extended keycodes (`vial_protocol >= 5`),
//!     replacing any low byte of `0x00` with `0xFF00 | (kc >> 8)` to avoid NUL bytes.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::VialError;
use crate::keycodes::{
    basic_keycode_printable_char, decode_keycode_for_protocol, parse_keycode_for_protocol,
    KeycodeLabel,
};
use crate::protocol::{
    SS_DELAY_CODE, SS_DOWN_CODE, SS_QMK_PREFIX, SS_TAP_CODE, SS_UP_CODE, VIAL_MACRO_EXT_DOWN,
    VIAL_MACRO_EXT_TAP, VIAL_MACRO_EXT_UP, VIAL_PROTOCOL_ADVANCED_MACROS, VIAL_PROTOCOL_EXT_MACROS,
};

/// Upper delay limit shown in the UI editor (64 seconds).
pub const MAX_MACRO_DELAY_MS: u32 = 64_000;

/// Highest delay representable by Vial's 2-byte zero-avoiding delay encoding (`254 + 254 * 255`).
pub const PROTOCOL_MAX_MACRO_DELAY_MS: u32 = 254 + 254 * 255;

/// One step inside a Vial macro.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MacroAction {
    Text { text: String },
    Tap { keycodes: Vec<KeycodeLabel> },
    Down { keycodes: Vec<KeycodeLabel> },
    Up { keycodes: Vec<KeycodeLabel> },
    Delay { ms: u32 },
}

/// Memory usage report returned when measuring draft macros before saving.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacroMeasureResult {
    pub used_bytes: usize,
    pub total_bytes: usize,
    pub fits: bool,
    pub per_macro_bytes: Vec<usize>,
}

/// Result returned after saving or reloading macros on an open keyboard session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacroSaveResult {
    pub used_bytes: usize,
    pub total_bytes: usize,
    pub macros: Vec<Vec<MacroAction>>,
}

/// Raw keystroke captured by the UI macro recorder before optimization.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordedKeyEvent {
    pub keycode: u16,
    pub is_down: bool,
    #[serde(default)]
    pub delay_ms: Option<u32>,
}

/// Encodes one macro's action list into Vial binary bytecode (without the trailing `0x00`).
pub fn serialize_macro(actions: &[MacroAction], vial_protocol: u32) -> Result<Vec<u8>, VialError> {
    let mut out = Vec::new();
    let is_v2 = vial_protocol >= VIAL_PROTOCOL_ADVANCED_MACROS;

    for action in actions {
        match action {
            MacroAction::Text { text } => {
                for &byte in text.as_bytes() {
                    if byte == 0x00 {
                        return Err(VialError::Protocol(
                            "Macro text cannot contain NUL (0x00) bytes.".into(),
                        ));
                    }
                    if byte >= 0x7F {
                        return Err(VialError::Protocol(format!(
                            "Macro text supports printable 7-bit ASCII only (found byte 0x{byte:02X})."
                        )));
                    }
                    if byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r') {
                        return Err(VialError::Protocol(format!(
                            "Macro text cannot contain reserved control byte 0x{byte:02X}."
                        )));
                    }
                }
                out.extend_from_slice(text.as_bytes());
            }
            MacroAction::Tap { keycodes } => {
                encode_key_sequence(
                    &mut out,
                    keycodes,
                    SS_TAP_CODE,
                    VIAL_MACRO_EXT_TAP,
                    vial_protocol,
                )?;
            }
            MacroAction::Down { keycodes } => {
                encode_key_sequence(
                    &mut out,
                    keycodes,
                    SS_DOWN_CODE,
                    VIAL_MACRO_EXT_DOWN,
                    vial_protocol,
                )?;
            }
            MacroAction::Up { keycodes } => {
                encode_key_sequence(
                    &mut out,
                    keycodes,
                    SS_UP_CODE,
                    VIAL_MACRO_EXT_UP,
                    vial_protocol,
                )?;
            }
            MacroAction::Delay { ms } => {
                if !is_v2 {
                    return Err(VialError::Unsupported(
                        "Macro delays require Vial protocol v2 or newer.".into(),
                    ));
                }
                if *ms > PROTOCOL_MAX_MACRO_DELAY_MS {
                    return Err(VialError::Protocol(format!(
                        "Macro delay {ms} ms exceeds maximum {PROTOCOL_MAX_MACRO_DELAY_MS} ms."
                    )));
                }
                let lo = ((ms % 255) + 1) as u8;
                let hi = ((ms / 255) + 1) as u8;
                out.extend_from_slice(&[SS_QMK_PREFIX, SS_DELAY_CODE, lo, hi]);
            }
        }
    }

    Ok(out)
}

fn encode_key_sequence(
    out: &mut Vec<u8>,
    keycodes: &[KeycodeLabel],
    basic_op: u8,
    ext_op: u8,
    vial_protocol: u32,
) -> Result<(), VialError> {
    let is_v2 = vial_protocol >= VIAL_PROTOCOL_ADVANCED_MACROS;
    let supports_ext = vial_protocol >= VIAL_PROTOCOL_EXT_MACROS;

    for kc in keycodes {
        if kc.code == 0 {
            return Err(VialError::Protocol(
                "KC_NO (0x0000) cannot be placed inside a macro.".into(),
            ));
        }

        if kc.code < 256 {
            if is_v2 {
                out.push(SS_QMK_PREFIX);
            }
            out.push(basic_op);
            out.push(kc.code as u8);
        } else {
            if !supports_ext {
                return Err(VialError::Unsupported(format!(
                    "Extended keycode {} (0x{:04X}) requires Vial protocol v5 or newer (this keyboard reports v{vial_protocol}).",
                    kc.qmk_id, kc.code
                )));
            }
            if kc.code >= 0xFF01 {
                return Err(VialError::Protocol(format!(
                    "Keycode 0x{:04X} cannot be encoded in Vial macro bytecode (conflicts with 0xFF00 zero-avoidance prefix).",
                    kc.code
                )));
            }
            // Match vial-qmk zero-avoidance rule: if low byte is 0, swap high byte into low byte with 0xFF tag.
            let encoded = if kc.code & 0x00FF == 0 {
                0xFF00 | (kc.code >> 8)
            } else {
                kc.code
            };
            let le = encoded.to_le_bytes();
            out.extend_from_slice(&[SS_QMK_PREFIX, ext_op, le[0], le[1]]);
        }
    }

    Ok(())
}

/// Encodes all macro slots into one NUL-separated buffer matching Vial firmware storage.
pub fn serialize_macros(
    macros: &[Vec<MacroAction>],
    macro_count: usize,
    vial_protocol: u32,
) -> Result<Vec<u8>, VialError> {
    if macro_count == 0 {
        return Ok(Vec::new());
    }
    if macros.len() != macro_count {
        return Err(VialError::Protocol(format!(
            "Expected {macro_count} macro slots, got {}.",
            macros.len()
        )));
    }

    let mut out = Vec::new();
    for macro_actions in macros {
        let encoded = serialize_macro(macro_actions, vial_protocol)?;
        out.extend_from_slice(&encoded);
        out.push(0x00);
    }
    Ok(out)
}

/// Measures per-slot and total EEPROM byte consumption for a list of draft macros.
pub fn measure_macros(
    macros: &[Vec<MacroAction>],
    macro_count: usize,
    macro_memory: usize,
    vial_protocol: u32,
) -> Result<MacroMeasureResult, VialError> {
    if macro_count == 0 {
        return Ok(MacroMeasureResult {
            used_bytes: 0,
            total_bytes: macro_memory,
            fits: true,
            per_macro_bytes: Vec::new(),
        });
    }
    if macros.len() != macro_count {
        return Err(VialError::Protocol(format!(
            "Expected {macro_count} macro slots, got {}.",
            macros.len()
        )));
    }

    let mut per_macro_bytes = Vec::with_capacity(macro_count);
    let mut used_bytes = 0usize;
    for macro_actions in macros {
        let len = serialize_macro(macro_actions, vial_protocol)?.len();
        per_macro_bytes.push(len);
        // Every slot uses its payload bytes plus one trailing 0x00 separator byte.
        used_bytes = used_bytes.saturating_add(len).saturating_add(1);
    }

    Ok(MacroMeasureResult {
        used_bytes,
        total_bytes: macro_memory,
        fits: used_bytes <= macro_memory,
        per_macro_bytes,
    })
}

/// Decodes one macro's raw bytecode slice (without trailing `0x00`) into UI-friendly steps.
pub fn deserialize_macro(data: &[u8], vial_protocol: u32) -> Vec<MacroAction> {
    if vial_protocol >= VIAL_PROTOCOL_ADVANCED_MACROS {
        deserialize_macro_v2(data, vial_protocol)
    } else {
        deserialize_macro_v1(data, vial_protocol)
    }
}

fn push_key_action(out: &mut Vec<MacroAction>, kind: u8, kc: KeycodeLabel) {
    match (out.last_mut(), kind) {
        (Some(MacroAction::Tap { keycodes }), SS_TAP_CODE) => keycodes.push(kc),
        (Some(MacroAction::Down { keycodes }), SS_DOWN_CODE) => keycodes.push(kc),
        (Some(MacroAction::Up { keycodes }), SS_UP_CODE) => keycodes.push(kc),
        (_, SS_TAP_CODE) => out.push(MacroAction::Tap { keycodes: vec![kc] }),
        (_, SS_DOWN_CODE) => out.push(MacroAction::Down { keycodes: vec![kc] }),
        (_, SS_UP_CODE) => out.push(MacroAction::Up { keycodes: vec![kc] }),
        _ => {}
    }
}

fn push_text_bytes(out: &mut Vec<MacroAction>, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let text = String::from_utf8_lossy(bytes);
    if let Some(MacroAction::Text { text: existing }) = out.last_mut() {
        existing.push_str(&text);
    } else {
        out.push(MacroAction::Text {
            text: text.into_owned(),
        });
    }
}

fn deserialize_macro_v1(data: &[u8], vial_protocol: u32) -> Vec<MacroAction> {
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut text_start = 0usize;

    while i < data.len() {
        let b = data[i];
        if b == SS_TAP_CODE || b == SS_DOWN_CODE || b == SS_UP_CODE {
            push_text_bytes(&mut out, &data[text_start..i]);
            if i + 1 >= data.len() {
                text_start = data.len();
                break;
            }
            let kc = decode_keycode_for_protocol(u16::from(data[i + 1]), vial_protocol);
            push_key_action(&mut out, b, kc);
            i += 2;
            text_start = i;
        } else {
            i += 1;
        }
    }

    push_text_bytes(&mut out, &data[text_start..]);
    out
}

fn deserialize_macro_v2(data: &[u8], vial_protocol: u32) -> Vec<MacroAction> {
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut text_start = 0usize;

    while i < data.len() {
        if data[i] == SS_QMK_PREFIX {
            push_text_bytes(&mut out, &data[text_start..i]);
            if i + 1 >= data.len() {
                text_start = data.len();
                break;
            }

            let op = data[i + 1];
            match op {
                SS_TAP_CODE | SS_DOWN_CODE | SS_UP_CODE => {
                    if i + 2 >= data.len() {
                        text_start = data.len();
                        break;
                    }
                    let kc = decode_keycode_for_protocol(u16::from(data[i + 2]), vial_protocol);
                    push_key_action(&mut out, op, kc);
                    i += 3;
                }
                VIAL_MACRO_EXT_TAP | VIAL_MACRO_EXT_DOWN | VIAL_MACRO_EXT_UP => {
                    if i + 3 >= data.len() {
                        text_start = data.len();
                        break;
                    }
                    let mut raw_kc = u16::from_le_bytes([data[i + 2], data[i + 3]]);
                    if raw_kc > 0xFF00 {
                        raw_kc = (raw_kc & 0x00FF) << 8;
                    }
                    let kind = match op {
                        VIAL_MACRO_EXT_TAP => SS_TAP_CODE,
                        VIAL_MACRO_EXT_DOWN => SS_DOWN_CODE,
                        _ => SS_UP_CODE,
                    };
                    let kc = decode_keycode_for_protocol(raw_kc, vial_protocol);
                    push_key_action(&mut out, kind, kc);
                    i += 4;
                }
                SS_DELAY_CODE => {
                    if i + 3 >= data.len() {
                        text_start = data.len();
                        break;
                    }
                    let ms = u32::from(data[i + 2].saturating_sub(1))
                        + u32::from(data[i + 3].saturating_sub(1)) * 255;
                    out.push(MacroAction::Delay { ms });
                    i += 4;
                }
                _ => {
                    // Skip unknown prefixed command pair safely.
                    i += 2;
                }
            }
            text_start = i;
        } else {
            i += 1;
        }
    }

    push_text_bytes(&mut out, &data[text_start..]);
    out
}

/// Splits a raw EEPROM macro buffer into `macro_count` deserialized macros and returns
/// `(macros, normalized_used_bytes)`.
pub fn deserialize_macros(
    raw_buffer: &[u8],
    macro_count: usize,
    vial_protocol: u32,
) -> (Vec<Vec<MacroAction>>, usize) {
    if macro_count == 0 {
        return (Vec::new(), 0);
    }

    let mut macros = Vec::with_capacity(macro_count);
    let mut normalized_bytes = 0usize;
    let mut parts = raw_buffer.split(|&b| b == 0x00);

    for _ in 0..macro_count {
        let slice = parts.next().unwrap_or(&[]);
        normalized_bytes = normalized_bytes
            .saturating_add(slice.len())
            .saturating_add(1);
        macros.push(deserialize_macro(slice, vial_protocol));
    }

    (macros, normalized_bytes)
}

/// Re-normalizes keycode labels inside a draft macro list using the active Vial protocol.
pub fn normalize_macros_labels(
    macros: &[Vec<MacroAction>],
    vial_protocol: u32,
) -> Vec<Vec<MacroAction>> {
    macros
        .iter()
        .map(|slot| {
            slot.iter()
                .map(|action| match action {
                    MacroAction::Text { text } => MacroAction::Text { text: text.clone() },
                    MacroAction::Tap { keycodes } => MacroAction::Tap {
                        keycodes: keycodes
                            .iter()
                            .map(|k| decode_keycode_for_protocol(k.code, vial_protocol))
                            .collect(),
                    },
                    MacroAction::Down { keycodes } => MacroAction::Down {
                        keycodes: keycodes
                            .iter()
                            .map(|k| decode_keycode_for_protocol(k.code, vial_protocol))
                            .collect(),
                    },
                    MacroAction::Up { keycodes } => MacroAction::Up {
                        keycodes: keycodes
                            .iter()
                            .map(|k| decode_keycode_for_protocol(k.code, vial_protocol))
                            .collect(),
                    },
                    MacroAction::Delay { ms } => MacroAction::Delay { ms: *ms },
                })
                .collect()
        })
        .collect()
}

/// Converts macros to the exact `.vil` JSON schema used by `vial-kb/vial-gui`:
/// `[["text", "..."], ["tap", "KC_A", "KC_B"], ["delay", 100]]`.
pub fn macros_to_vil_values(macros: &[Vec<MacroAction>]) -> Vec<Value> {
    macros
        .iter()
        .map(|slot| {
            let items: Vec<Value> = slot
                .iter()
                .map(|action| match action {
                    MacroAction::Text { text } => json!(["text", text]),
                    MacroAction::Tap { keycodes } => key_action_to_vil("tap", keycodes),
                    MacroAction::Down { keycodes } => key_action_to_vil("down", keycodes),
                    MacroAction::Up { keycodes } => key_action_to_vil("up", keycodes),
                    MacroAction::Delay { ms } => json!(["delay", ms]),
                })
                .collect();
            Value::Array(items)
        })
        .collect()
}

fn key_action_to_vil(tag: &str, keycodes: &[KeycodeLabel]) -> Value {
    let mut arr = Vec::with_capacity(keycodes.len() + 1);
    arr.push(Value::String(tag.to_string()));
    for kc in keycodes {
        arr.push(Value::String(kc.qmk_id.clone()));
    }
    Value::Array(arr)
}

/// Parses `.vil` macro entries into `macro_count` normalized action lists.
/// Unknown tags are safely ignored to stay forward-compatible with newer `.vil` files.
pub fn vil_values_to_macros(
    values: &[Value],
    macro_count: usize,
    vial_protocol: u32,
) -> Result<Vec<Vec<MacroAction>>, VialError> {
    let mut out = Vec::with_capacity(macro_count);

    for slot_val in values.iter().take(macro_count) {
        let Some(actions_arr) = slot_val.as_array() else {
            return Err(VialError::InvalidBackup(
                "Each macro entry in .vil must be a JSON array.".into(),
            ));
        };

        let mut slot = Vec::new();
        for act_val in actions_arr {
            let Some(parts) = act_val.as_array() else {
                continue;
            };
            let Some(tag) = parts.first().and_then(Value::as_str) else {
                continue;
            };

            match tag {
                "text" => {
                    if let Some(text) = parts.get(1).and_then(Value::as_str) {
                        slot.push(MacroAction::Text {
                            text: text.to_string(),
                        });
                    }
                }
                "tap" | "down" | "up" => {
                    let mut keycodes = Vec::new();
                    for item in parts.iter().skip(1) {
                        let code = parse_vil_macro_keycode(item, vial_protocol)?;
                        if code != 0 {
                            keycodes.push(decode_keycode_for_protocol(code, vial_protocol));
                        }
                    }
                    if !keycodes.is_empty() {
                        let action = match tag {
                            "tap" => MacroAction::Tap { keycodes },
                            "down" => MacroAction::Down { keycodes },
                            _ => MacroAction::Up { keycodes },
                        };
                        slot.push(action);
                    }
                }
                "delay" => {
                    if let Some(ms) = parts.get(1).and_then(Value::as_u64) {
                        let clamped = ms.min(u64::from(PROTOCOL_MAX_MACRO_DELAY_MS)) as u32;
                        slot.push(MacroAction::Delay { ms: clamped });
                    }
                }
                _ => {}
            }
        }
        out.push(slot);
    }

    while out.len() < macro_count {
        out.push(Vec::new());
    }

    Ok(out)
}

fn parse_vil_macro_keycode(val: &Value, vial_protocol: u32) -> Result<u16, VialError> {
    match val {
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                if u <= u64::from(u16::MAX) {
                    return Ok(u as u16);
                }
            }
            Err(VialError::InvalidBackup(format!(
                "Invalid numeric macro keycode in backup: {val}"
            )))
        }
        Value::String(s) => parse_keycode_for_protocol(s, vial_protocol),
        _ => Err(VialError::InvalidBackup(format!(
            "Unexpected macro keycode entry in backup: {val}"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawStep {
    Down(u16),
    Up(u16),
    Tap(u16),
    Delay(u32),
}

/// Converts raw captured key events into clean, compact macro actions.
///
/// - Drops duplicate consecutive Down/Up events caused by OS key repeat.
/// - Collapses matching `Down(k)` + `Up(k)` pairs into `Tap(k)`.
/// - When `include_delays` is false, turns runs of 2+ printable basic taps into `Text`.
/// - Merges adjacent `Tap`/`Down`/`Up` steps of the same kind.
pub fn optimize_recorded_events(
    events: &[RecordedKeyEvent],
    include_delays: bool,
    vial_protocol: u32,
) -> Vec<MacroAction> {
    let keep_delays = include_delays && vial_protocol >= VIAL_PROTOCOL_ADVANCED_MACROS;

    // 1. Remove KC_NO and duplicate key-repeat events while preserving accumulated hold delay.
    let mut steps: Vec<RawStep> = Vec::new();
    let mut last_key_event: Option<(u16, bool)> = None;
    let mut pending_delay: u32 = 0;

    for ev in events {
        if ev.keycode == 0 {
            continue;
        }
        if last_key_event == Some((ev.keycode, ev.is_down)) {
            if keep_delays {
                if let Some(raw_ms) = ev.delay_ms {
                    pending_delay = pending_delay.saturating_add(raw_ms).min(MAX_MACRO_DELAY_MS);
                }
            }
            continue;
        }
        if keep_delays {
            let total_delay = pending_delay
                .saturating_add(ev.delay_ms.unwrap_or(0))
                .min(MAX_MACRO_DELAY_MS);
            pending_delay = 0;
            if total_delay >= 10 {
                steps.push(RawStep::Delay(total_delay));
            }
        }
        steps.push(if ev.is_down {
            RawStep::Down(ev.keycode)
        } else {
            RawStep::Up(ev.keycode)
        });
        last_key_event = Some((ev.keycode, ev.is_down));
    }

    // 2. Collapse adjacent Down(k) + Up(k) into Tap(k).
    let mut tapped: Vec<RawStep> = Vec::with_capacity(steps.len());
    let mut i = 0usize;
    while i < steps.len() {
        if i + 1 < steps.len() {
            if let (RawStep::Down(a), RawStep::Up(b)) = (steps[i], steps[i + 1]) {
                if a == b {
                    tapped.push(RawStep::Tap(a));
                    i += 2;
                    continue;
                }
            }
        }
        tapped.push(steps[i]);
        i += 1;
    }

    // 3. Emit final MacroAction list (collapsing printable runs into Text when delays are off).
    let mut out: Vec<MacroAction> = Vec::new();
    let mut j = 0usize;
    while j < tapped.len() {
        if !keep_delays {
            if let RawStep::Tap(code) = tapped[j] {
                if let Some(first_ch) = basic_keycode_printable_char(code) {
                    let mut text = String::new();
                    text.push(first_ch);
                    let mut k = j + 1;
                    while k < tapped.len() {
                        if let RawStep::Tap(next_code) = tapped[k] {
                            if let Some(ch) = basic_keycode_printable_char(next_code) {
                                text.push(ch);
                                k += 1;
                                continue;
                            }
                        }
                        break;
                    }
                    if text.len() >= 2 {
                        push_text_bytes(&mut out, text.as_bytes());
                        j = k;
                        continue;
                    }
                }
            }
        }

        match tapped[j] {
            RawStep::Tap(code) => {
                push_key_action(
                    &mut out,
                    SS_TAP_CODE,
                    decode_keycode_for_protocol(code, vial_protocol),
                );
            }
            RawStep::Down(code) => {
                push_key_action(
                    &mut out,
                    SS_DOWN_CODE,
                    decode_keycode_for_protocol(code, vial_protocol),
                );
            }
            RawStep::Up(code) => {
                push_key_action(
                    &mut out,
                    SS_UP_CODE,
                    decode_keycode_for_protocol(code, vial_protocol),
                );
            }
            RawStep::Delay(ms) => out.push(MacroAction::Delay { ms }),
        }
        j += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_round_trips_text_basic_extended_zero_avoidance_and_delays() {
        let actions = vec![
            MacroAction::Text {
                text: "Hello!".into(),
            },
            MacroAction::Tap {
                keycodes: vec![
                    decode_keycode_for_protocol(0x0028, 6), // KC_ENT (8-bit)
                    decode_keycode_for_protocol(0x0106, 6), // LCTL(KC_C) (16-bit)
                    decode_keycode_for_protocol(0x0100, 6), // low byte == 0 -> 0xFF01
                    decode_keycode_for_protocol(0x5200, 6), // TO(0), low byte == 0 -> 0xFF52
                    decode_keycode_for_protocol(0x7700, 6), // M0, low byte == 0 -> 0xFF77
                ],
            },
            MacroAction::Down {
                keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)],
            },
            MacroAction::Up {
                keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)],
            },
            MacroAction::Delay { ms: 0 },
            MacroAction::Delay { ms: 100 },
            MacroAction::Delay { ms: 255 },
            MacroAction::Delay { ms: 1000 },
            MacroAction::Delay { ms: 64_000 },
            MacroAction::Delay {
                ms: PROTOCOL_MAX_MACRO_DELAY_MS,
            },
        ];

        let encoded = serialize_macro(&actions, 6).expect("v2 serialize should succeed");
        // No NUL bytes may appear inside a single macro body.
        assert!(!encoded.contains(&0x00));

        let decoded = deserialize_macro(&encoded, 6);
        assert_eq!(decoded, actions);
    }

    #[test]
    fn v1_round_trips_text_and_basic_keys_and_rejects_v2_features() {
        let actions = vec![
            MacroAction::Text { text: "hi".into() },
            MacroAction::Down {
                keycodes: vec![decode_keycode_for_protocol(0x00E1, 1)],
            },
            MacroAction::Tap {
                keycodes: vec![decode_keycode_for_protocol(0x0004, 1)],
            },
            MacroAction::Up {
                keycodes: vec![decode_keycode_for_protocol(0x00E1, 1)],
            },
        ];
        let encoded = serialize_macro(&actions, 1).expect("v1 serialize");
        assert_eq!(
            encoded,
            vec![b'h', b'i', 0x02, 0xE1, 0x01, 0x04, 0x03, 0xE1]
        );
        assert_eq!(deserialize_macro(&encoded, 1), actions);

        assert!(serialize_macro(&[MacroAction::Delay { ms: 50 }], 1).is_err());
        assert!(serialize_macro(
            &[MacroAction::Tap {
                keycodes: vec![decode_keycode_for_protocol(0x0106, 4)],
            }],
            4
        )
        .is_err());
    }

    #[test]
    fn rejects_nul_bytes_and_kc_no() {
        assert!(serialize_macro(
            &[MacroAction::Text {
                text: "a\0b".into()
            }],
            6
        )
        .is_err());
        assert!(serialize_macro(
            &[MacroAction::Text {
                text: "a\x01b".into()
            }],
            6
        )
        .is_err());
        assert!(serialize_macro(
            &[MacroAction::Tap {
                keycodes: vec![decode_keycode_for_protocol(0x0000, 6)],
            }],
            6
        )
        .is_err());
    }

    #[test]
    fn vil_json_round_trip_matches_vial_gui_format() {
        let macros = vec![
            vec![
                MacroAction::Text {
                    text: "Hello World".into(),
                },
                MacroAction::Tap {
                    keycodes: vec![
                        decode_keycode_for_protocol(0x0004, 6),
                        decode_keycode_for_protocol(0x0005, 6),
                    ],
                },
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)],
                },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)],
                },
                MacroAction::Delay { ms: 100 },
            ],
            vec![],
        ];

        let vil = macros_to_vil_values(&macros);
        assert_eq!(
            Value::Array(vil.clone()),
            json!([
                [
                    ["text", "Hello World"],
                    ["tap", "KC_A", "KC_B"],
                    ["down", "KC_LCTL"],
                    ["up", "KC_LCTL"],
                    ["delay", 100]
                ],
                []
            ])
        );

        let restored = vil_values_to_macros(&vil, 3, 6).expect("parse vil macros");
        assert_eq!(restored.len(), 3);
        assert_eq!(restored[0], macros[0]);
        assert!(restored[1].is_empty());
        assert!(restored[2].is_empty());
    }

    #[test]
    fn optimizer_removes_repeats_collapses_taps_text_and_keeps_delays() {
        let events = vec![
            RecordedKeyEvent {
                keycode: 0x000B, // H
                is_down: true,
                delay_ms: None,
            },
            RecordedKeyEvent {
                keycode: 0x000B, // H repeat
                is_down: true,
                delay_ms: Some(30),
            },
            RecordedKeyEvent {
                keycode: 0x000B,
                is_down: false,
                delay_ms: Some(25),
            },
            RecordedKeyEvent {
                keycode: 0x000C, // I
                is_down: true,
                delay_ms: Some(120),
            },
            RecordedKeyEvent {
                keycode: 0x000C,
                is_down: false,
                delay_ms: Some(4), // below 10ms threshold
            },
            RecordedKeyEvent {
                keycode: 0x00E1, // LShift down
                is_down: true,
                delay_ms: None,
            },
            RecordedKeyEvent {
                keycode: 0x0004, // A tap while Shift held
                is_down: true,
                delay_ms: None,
            },
            RecordedKeyEvent {
                keycode: 0x0004,
                is_down: false,
                delay_ms: None,
            },
            RecordedKeyEvent {
                keycode: 0x00E1, // LShift up
                is_down: false,
                delay_ms: None,
            },
        ];

        let no_delays = optimize_recorded_events(&events, false, 6);
        assert_eq!(
            no_delays,
            vec![
                MacroAction::Text { text: "hi".into() },
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x00E1, 6)],
                },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x0004, 6)],
                },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x00E1, 6)],
                },
            ]
        );

        let with_delays = optimize_recorded_events(&events, true, 6);
        assert_eq!(
            with_delays,
            vec![
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x000B, 6)],
                },
                MacroAction::Delay { ms: 55 },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x000B, 6)],
                },
                MacroAction::Delay { ms: 120 },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x000C, 6)],
                },
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x00E1, 6)],
                },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x0004, 6)],
                },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x00E1, 6)],
                },
            ]
        );
    }
}
