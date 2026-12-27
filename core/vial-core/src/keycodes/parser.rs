use crate::error::VialError;
use crate::protocol::VIAL_PROTOCOL_KEYCODES_V6;

use super::tables::{KEY_DEFS, MOUSE_DEFS_V5, QUANTUM_DEFS_V5};
use super::{
    is_v6_only_mouse_code, is_v6_protocol, mod_tap_base, osm_base, QK_MACRO_V5, QK_MACRO_V6,
    QK_TAP_DANCE,
};

/// Highest valid macro index on Vial v5 so it does not overlap `QK_KB` (`0x5F80`).
pub(super) const MAX_MACRO_INDEX_V5: u16 = 0x5F7F - QK_MACRO_V5;
/// Maximum modifier-wrapper nesting depth when parsing keycode strings (prevents stack overflow).
const MAX_KEYCODE_NESTING: usize = 8;
/// Maximum length of a single keycode expression string.
const MAX_KEYCODE_EXPR_LEN: usize = 256;

/// Parses a QMK/Vial keycode string using Vial protocol v6 rules.
pub fn parse_keycode(input: &str) -> Result<u16, VialError> {
    parse_keycode_for_protocol(input, VIAL_PROTOCOL_KEYCODES_V6)
}

/// Parses a QMK/Vial keycode string (e.g. `KC_A`, `M0`, `LCTL(KC_C)`, `0x0004`)
/// using the connected keyboard's Vial protocol version.
pub fn parse_keycode_for_protocol(input: &str, vial_protocol: u32) -> Result<u16, VialError> {
    parse_keycode_inner(input, vial_protocol, 0)
}

fn parse_keycode_inner(input: &str, vial_protocol: u32, depth: usize) -> Result<u16, VialError> {
    if depth > MAX_KEYCODE_NESTING {
        return Err(VialError::InvalidKeycode(format!(
            "Keycode nesting exceeds maximum depth ({MAX_KEYCODE_NESTING})"
        )));
    }

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(VialError::InvalidKeycode("Keycode cannot be empty".into()));
    }
    if trimmed.len() > MAX_KEYCODE_EXPR_LEN {
        return Err(VialError::InvalidKeycode(format!(
            "Keycode expression is too long ({} chars, limit {MAX_KEYCODE_EXPR_LEN})",
            trimmed.len()
        )));
    }

    // Hex literal (e.g. 0x0004)
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u16::from_str_radix(hex, 16)
            .map_err(|_| VialError::InvalidKeycode(format!("Invalid hex keycode '{trimmed}'")));
    }

    // Decimal literal (e.g. 4)
    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        return trimmed
            .parse::<u16>()
            .map_err(|_| VialError::InvalidKeycode(format!("Keycode out of range: '{trimmed}'")));
    }

    let upper = trimmed.to_ascii_uppercase();

    // Vial macro keycodes: M0..M255 (aliases: MACRO0, QK_MACRO_0)
    if let Some(idx) = parse_macro_index_token(&upper) {
        if is_v6_protocol(vial_protocol) {
            if idx <= 255 {
                return Ok(QK_MACRO_V6 + idx);
            }
            return Err(VialError::InvalidKeycode(format!(
                "Macro index must be 0..=255, got {idx}"
            )));
        } else if idx <= MAX_MACRO_INDEX_V5 {
            return Ok(QK_MACRO_V5 + idx);
        } else {
            return Err(VialError::InvalidKeycode(format!(
                "Macro index must be 0..={MAX_MACRO_INDEX_V5} on Vial v{vial_protocol}, got {idx}"
            )));
        }
    }

    // Function-style macros: NAME(arg) or NAME(arg1, arg2)
    if let Some(open_idx) = upper.find('(') {
        if !upper.ends_with(')') {
            return Err(VialError::InvalidKeycode(format!(
                "Missing closing ')' in '{trimmed}'"
            )));
        }
        let func = upper[..open_idx].trim();
        let inner = trimmed[open_idx + 1..trimmed.len() - 1].trim();
        return parse_macro_keycode(func, inner, vial_protocol, depth + 1);
    }

    // Exact match against protocol-appropriate static definitions and aliases
    if !is_v6_protocol(vial_protocol) {
        for def in MOUSE_DEFS_V5.iter().chain(QUANTUM_DEFS_V5.iter()) {
            if def.qmk_id == upper || def.aliases.iter().any(|a| *a == upper) {
                return Ok(def.code);
            }
        }
        for def in KEY_DEFS {
            if def.category == "quantum" || is_v6_only_mouse_code(def.code) {
                continue;
            }
            if def.qmk_id == upper || def.aliases.iter().any(|a| *a == upper) {
                return Ok(def.code);
            }
        }
    } else {
        for def in KEY_DEFS {
            if def.qmk_id == upper || def.aliases.iter().any(|a| *a == upper) {
                return Ok(def.code);
            }
        }
    }

    Err(VialError::InvalidKeycode(format!(
        "Unknown keycode '{trimmed}'"
    )))
}

fn parse_macro_index_token(upper: &str) -> Option<u16> {
    let digits = upper
        .strip_prefix("QK_MACRO_")
        .or_else(|| upper.strip_prefix("MACRO"))
        .or_else(|| upper.strip_prefix('M'))?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u16>().ok()
}

fn parse_macro_keycode(
    func: &str,
    inner: &str,
    vial_protocol: u32,
    depth: usize,
) -> Result<u16, VialError> {
    let v6 = is_v6_protocol(vial_protocol);
    match func {
        "MO" => parse_layer_key(if v6 { 0x5220 } else { 0x5100 }, inner, "MO", 31),
        "TO" => parse_layer_key(
            if v6 { 0x5200 } else { 0x5010 },
            inner,
            "TO",
            if v6 { 31 } else { 15 },
        ),
        "DF" => parse_layer_key(if v6 { 0x5240 } else { 0x5200 }, inner, "DF", 31),
        "TG" => parse_layer_key(if v6 { 0x5260 } else { 0x5300 }, inner, "TG", 31),
        "OSL" => parse_layer_key(if v6 { 0x5280 } else { 0x5400 }, inner, "OSL", 31),
        "TT" => parse_layer_key(if v6 { 0x52C0 } else { 0x5800 }, inner, "TT", 31),
        "TD" => {
            let idx = parse_number_u8(inner, "TD index")?;
            Ok(QK_TAP_DANCE + u16::from(idx))
        }
        "LT" => {
            let (layer_str, kc_str) = split_two_args(inner, "LT")?;
            let layer = parse_number_u8(layer_str, "LT layer")?;
            if layer > 15 {
                return Err(VialError::InvalidKeycode(format!(
                    "LT layer must be 0..=15, got {layer}"
                )));
            }
            let inner_code = parse_keycode_inner(kc_str, vial_protocol, depth)?;
            if inner_code > 0x00FF {
                return Err(VialError::InvalidKeycode(format!(
                    "LT inner keycode must be basic (0x0000..=0x00FF), got 0x{inner_code:04X}"
                )));
            }
            Ok(0x4000 | (u16::from(layer) << 8) | inner_code)
        }
        "LCTL" | "C" => apply_mod_mask(0x01, inner, func, vial_protocol, depth),
        "LSFT" | "S" => apply_mod_mask(0x02, inner, func, vial_protocol, depth),
        "LALT" | "A" | "LOPT" => apply_mod_mask(0x04, inner, func, vial_protocol, depth),
        "LGUI" | "G" | "LCMD" | "LWIN" => apply_mod_mask(0x08, inner, func, vial_protocol, depth),
        "RCTL" => apply_mod_mask(0x11, inner, func, vial_protocol, depth),
        "RSFT" => apply_mod_mask(0x12, inner, func, vial_protocol, depth),
        "RALT" | "ALGR" | "ROPT" => apply_mod_mask(0x14, inner, func, vial_protocol, depth),
        "RGUI" | "RCMD" | "RWIN" => apply_mod_mask(0x18, inner, func, vial_protocol, depth),
        "C_S" | "LCS" => apply_mod_mask(0x03, inner, func, vial_protocol, depth),
        "RCS" => apply_mod_mask(0x13, inner, func, vial_protocol, depth),
        "LCA" => apply_mod_mask(0x05, inner, func, vial_protocol, depth),
        "LSA" => apply_mod_mask(0x06, inner, func, vial_protocol, depth),
        "SGUI" => apply_mod_mask(0x0A, inner, func, vial_protocol, depth),
        "MEH" => apply_mod_mask(0x07, inner, func, vial_protocol, depth),
        "HYPR" => apply_mod_mask(0x0F, inner, func, vial_protocol, depth),
        "LCTL_T" | "CTL_T" => build_mod_tap(0x01, inner, func, vial_protocol, depth),
        "LSFT_T" | "SFT_T" => build_mod_tap(0x02, inner, func, vial_protocol, depth),
        "LALT_T" | "ALT_T" => build_mod_tap(0x04, inner, func, vial_protocol, depth),
        "LGUI_T" | "GUI_T" | "CMD_T" | "WIN_T" => {
            build_mod_tap(0x08, inner, func, vial_protocol, depth)
        }
        "RCTL_T" => build_mod_tap(0x11, inner, func, vial_protocol, depth),
        "RSFT_T" => build_mod_tap(0x12, inner, func, vial_protocol, depth),
        "RALT_T" => build_mod_tap(0x14, inner, func, vial_protocol, depth),
        "RGUI_T" => build_mod_tap(0x18, inner, func, vial_protocol, depth),
        "MEH_T" => build_mod_tap(0x07, inner, func, vial_protocol, depth),
        "ALL_T" => build_mod_tap(0x0F, inner, func, vial_protocol, depth),
        "MT" => {
            let (mask_str, kc_str) = split_two_args(inner, "MT")?;
            let mask = parse_mod_bits(mask_str)?;
            build_mod_tap(mask, kc_str, "MT", vial_protocol, depth)
        }
        "OSM" => {
            let mask = parse_mod_bits(inner)?;
            Ok(osm_base(vial_protocol) | u16::from(mask & 0x1F))
        }
        _ => Err(VialError::InvalidKeycode(format!(
            "Unsupported keycode macro '{func}(...)'"
        ))),
    }
}

fn parse_layer_key(base: u16, inner: &str, name: &str, max_layer: u8) -> Result<u16, VialError> {
    let layer = parse_number_u8(inner, name)?;
    if layer > max_layer {
        return Err(VialError::InvalidKeycode(format!(
            "{name} layer must be 0..={max_layer}, got {layer}"
        )));
    }
    Ok(base + u16::from(layer))
}

fn apply_mod_mask(
    mod_bits: u8,
    inner: &str,
    func: &str,
    vial_protocol: u32,
    depth: usize,
) -> Result<u16, VialError> {
    let inner_code = parse_keycode_inner(inner, vial_protocol, depth)?;
    // Allow nesting modifier wrappers such as LCTL(LSFT(KC_C))
    if inner_code > 0x1FFF {
        return Err(VialError::InvalidKeycode(format!(
            "{func} cannot wrap keycode 0x{inner_code:04X}"
        )));
    }
    let existing_mods = ((inner_code >> 8) & 0x1F) as u8;
    let base_key = inner_code & 0x00FF;
    let combined = existing_mods | mod_bits;
    Ok((u16::from(combined) << 8) | base_key)
}

fn build_mod_tap(
    mod_bits: u8,
    inner: &str,
    func: &str,
    vial_protocol: u32,
    depth: usize,
) -> Result<u16, VialError> {
    let inner_code = parse_keycode_inner(inner, vial_protocol, depth)?;
    if inner_code > 0x00FF {
        return Err(VialError::InvalidKeycode(format!(
            "{func} inner keycode must be basic (0x0000..=0x00FF), got 0x{inner_code:04X}"
        )));
    }
    Ok(mod_tap_base(vial_protocol) | (u16::from(mod_bits & 0x1F) << 8) | inner_code)
}

fn split_two_args<'a>(inner: &'a str, name: &str) -> Result<(&'a str, &'a str), VialError> {
    let (first, second) = inner
        .split_once(',')
        .ok_or_else(|| VialError::InvalidKeycode(format!("{name} requires two arguments")))?;
    Ok((first.trim(), second.trim()))
}

fn parse_number_u8(text: &str, context: &str) -> Result<u8, VialError> {
    let t = text.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u8::from_str_radix(hex, 16)
            .map_err(|_| VialError::InvalidKeycode(format!("Invalid hex value for {context}: {t}")))
    } else {
        t.parse::<u8>()
            .map_err(|_| VialError::InvalidKeycode(format!("Invalid number for {context}: {t}")))
    }
}

fn parse_mod_bits(expr: &str) -> Result<u8, VialError> {
    let mut mask = 0u8;
    for part in expr.split('|') {
        let token = part.trim().to_ascii_uppercase();
        let bit = match token.as_str() {
            "MOD_LCTL" | "LCTL" => 0x01,
            "MOD_LSFT" | "LSFT" => 0x02,
            "MOD_LALT" | "LALT" => 0x04,
            "MOD_LGUI" | "LGUI" => 0x08,
            "MOD_RCTL" | "RCTL" => 0x11,
            "MOD_RSFT" | "RSFT" => 0x12,
            "MOD_RALT" | "RALT" => 0x14,
            "MOD_RGUI" | "RGUI" => 0x18,
            "MOD_MEH" | "MEH" => 0x07,
            "MOD_HYPR" | "HYPR" => 0x0F,
            other => parse_number_u8(other, "modifier mask")?,
        };
        mask |= bit;
    }
    Ok(mask & 0x1F)
}
