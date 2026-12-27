use serde::{Deserialize, Serialize};

use crate::protocol::{MAX_LAYERS, VIAL_PROTOCOL_KEYCODES_V6};

mod parser;
mod tables;
#[cfg(test)]
mod tests;

use parser::MAX_MACRO_INDEX_V5;
pub use parser::{parse_keycode, parse_keycode_for_protocol};
use tables::{
    KeyDef, EXTRA_MOD_SHORTCUTS, EXTRA_MOD_TAP_PRESETS, KEY_DEFS, MOUSE_DEFS_V5, OSM_PRESET_MODS,
    QUANTUM_DEFS_V5,
};

/// Base keycode for Vial macro keys (`M0`, `M1`, ...) on Vial protocol v5 and earlier.
pub const QK_MACRO_V5: u16 = 0x5F12;
/// Base keycode for Vial macro keys (`M0`, `M1`, ...) on Vial protocol v6 and newer.
pub const QK_MACRO_V6: u16 = 0x7700;
/// Base keycode for Vial tap dance keys (`TD(0)`, `TD(1)`, ...) on v5 and v6.
pub const QK_TAP_DANCE: u16 = 0x5700;

/// Human-readable representation of a 16-bit QMK/Vial keycode.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeycodeLabel {
    pub code: u16,
    pub qmk_id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac_label: Option<String>,
}

impl KeycodeLabel {
    fn new(code: u16, qmk_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            code,
            qmk_id: qmk_id.into(),
            label: label.into(),
            mac_label: None,
        }
    }

    fn with_mac_label(mut self, mac_label: Option<&str>) -> Self {
        self.mac_label = mac_label.map(str::to_string);
        self
    }
}

/// One keycode item displayed inside the searchable categorized palette.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeycodeEntry {
    pub code: u16,
    pub qmk_id: String,
    pub label: String,
    pub mac_label: Option<String>,
    pub category: String,
    pub aliases: Vec<String>,
}

/// A named category of keycodes for the UI palette.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeycodeCategory {
    pub id: String,
    pub name: String,
    pub keycodes: Vec<KeycodeEntry>,
}

fn is_v6_protocol(vial_protocol: u32) -> bool {
    vial_protocol >= VIAL_PROTOCOL_KEYCODES_V6
}

fn mod_tap_base(vial_protocol: u32) -> u16 {
    if is_v6_protocol(vial_protocol) {
        0x2000
    } else {
        0x6000
    }
}

fn osm_base(vial_protocol: u32) -> u16 {
    if is_v6_protocol(vial_protocol) {
        0x52A0
    } else {
        0x5500
    }
}

fn is_v6_only_mouse_code(code: u16) -> bool {
    (0x00CD..=0x00DF).contains(&code)
}

fn lookup_static_def(code: u16, vial_protocol: u32) -> Option<&'static KeyDef> {
    if !is_v6_protocol(vial_protocol) {
        if let Some(def) = MOUSE_DEFS_V5.iter().find(|d| d.code == code) {
            return Some(def);
        }
        if let Some(def) = QUANTUM_DEFS_V5.iter().find(|d| d.code == code) {
            return Some(def);
        }
        // Hide v6-only quantum and mouse ranges when decoding v5 keyboards.
        if is_v6_only_mouse_code(code) {
            return None;
        }
        return KEY_DEFS
            .iter()
            .find(|d| d.code == code && d.category != "quantum");
    }
    KEY_DEFS.iter().find(|d| d.code == code)
}

/// Decodes a 16-bit QMK/Vial keycode using Vial protocol v6 rules.
pub fn decode_keycode(code: u16) -> KeycodeLabel {
    decode_keycode_for_protocol(code, VIAL_PROTOCOL_KEYCODES_V6)
}

/// Decodes a 16-bit QMK/Vial keycode using the connected keyboard's Vial protocol version.
pub fn decode_keycode_for_protocol(code: u16, vial_protocol: u32) -> KeycodeLabel {
    let v6 = is_v6_protocol(vial_protocol);

    if v6 && (QK_MACRO_V6..=0x77FF).contains(&code) {
        let idx = code - QK_MACRO_V6;
        let name = format!("M{idx}");
        return KeycodeLabel::new(code, name.clone(), name);
    }
    if !v6 && (QK_MACRO_V5..=0x5F7F).contains(&code) {
        let idx = code - QK_MACRO_V5;
        let name = format!("M{idx}");
        return KeycodeLabel::new(code, name.clone(), name);
    }

    if let Some(def) = lookup_static_def(code, vial_protocol) {
        return KeycodeLabel::new(
            def.code,
            def.qmk_id,
            if def.code == 0x0000 { "" } else { def.label },
        )
        .with_mac_label(def.mac_label);
    }

    // Modified basic keys (0x0100..=0x1FFF): 5-bit mod mask + 8-bit basic keycode
    if (0x0100..=0x1FFF).contains(&code) {
        let mods = ((code >> 8) & 0x1F) as u8;
        if (mods & 0x0F) == 0 {
            let hex = format!("0x{code:04X}");
            return KeycodeLabel::new(code, hex.clone(), hex);
        }
        let inner = decode_keycode_for_protocol(code & 0x00FF, vial_protocol);
        let qmk_id = format_mod_wrapper(mods, &inner.qmk_id);
        let label = format_mod_label(mods, &inner.label);
        return KeycodeLabel::new(code, qmk_id, label);
    }

    // Mod-Tap: v6 uses 0x2000..=0x3FFF, v5 uses 0x6000..=0x7FFF.
    let mt_range = if v6 { 0x2000..=0x3FFF } else { 0x6000..=0x7FFF };
    if mt_range.contains(&code) {
        let mods = ((code >> 8) & 0x1F) as u8;
        if (mods & 0x0F) == 0 {
            let hex = format!("0x{code:04X}");
            return KeycodeLabel::new(code, hex.clone(), hex);
        }
        let inner = decode_keycode_for_protocol(code & 0x00FF, vial_protocol);
        let (qmk_id, label) = format_mod_tap(mods, &inner.qmk_id, &inner.label);
        return KeycodeLabel::new(code, qmk_id, label);
    }

    // Layer tap: LT(layer, basic_kc) (identical in v5 and v6)
    if (0x4000..=0x4FFF).contains(&code) {
        let layer = (code >> 8) & 0x0F;
        let inner_info = decode_keycode_for_protocol(code & 0x00FF, vial_protocol);
        return KeycodeLabel::new(
            code,
            format!("LT({layer}, {})", inner_info.qmk_id),
            format!("LT{layer} {}", inner_info.label),
        );
    }

    // QMK tap dance range (0x5700..=0x57FF, identical in v5 and v6)
    if (0x5700..=0x57FF).contains(&code) {
        let idx = code - QK_TAP_DANCE;
        let name = format!("TD({idx})");
        return KeycodeLabel::new(code, name.clone(), name);
    }

    // Layer switching & One-Shot Modifiers (ranges differ between v5 and v6)
    if v6 {
        match code {
            0x5200..=0x521F => {
                let layer = code - 0x5200;
                KeycodeLabel::new(code, format!("TO({layer})"), format!("TO({layer})"))
            }
            0x5220..=0x523F => {
                let layer = code - 0x5220;
                KeycodeLabel::new(code, format!("MO({layer})"), format!("MO({layer})"))
            }
            0x5240..=0x525F => {
                let layer = code - 0x5240;
                KeycodeLabel::new(code, format!("DF({layer})"), format!("DF({layer})"))
            }
            0x5260..=0x527F => {
                let layer = code - 0x5260;
                KeycodeLabel::new(code, format!("TG({layer})"), format!("TG({layer})"))
            }
            0x5280..=0x529F => {
                let layer = code - 0x5280;
                KeycodeLabel::new(code, format!("OSL({layer})"), format!("OSL({layer})"))
            }
            0x52A0..=0x52BF => {
                let mods = (code & 0x1F) as u8;
                let name = mod_const_name(mods);
                KeycodeLabel::new(
                    code,
                    format!("OSM({name})"),
                    format!("OSM {}", mod_short_label(mods)),
                )
            }
            0x52C0..=0x52DF => {
                let layer = code - 0x52C0;
                KeycodeLabel::new(code, format!("TT({layer})"), format!("TT({layer})"))
            }
            _ => {
                let hex = format!("0x{code:04X}");
                KeycodeLabel::new(code, hex.clone(), hex)
            }
        }
    } else {
        match code {
            0x5000..=0x501F => {
                let layer = code & 0x0F;
                KeycodeLabel::new(code, format!("TO({layer})"), format!("TO({layer})"))
            }
            0x5100..=0x511F => {
                let layer = code - 0x5100;
                KeycodeLabel::new(code, format!("MO({layer})"), format!("MO({layer})"))
            }
            0x5200..=0x521F => {
                let layer = code - 0x5200;
                KeycodeLabel::new(code, format!("DF({layer})"), format!("DF({layer})"))
            }
            0x5300..=0x531F => {
                let layer = code - 0x5300;
                KeycodeLabel::new(code, format!("TG({layer})"), format!("TG({layer})"))
            }
            0x5400..=0x541F => {
                let layer = code - 0x5400;
                KeycodeLabel::new(code, format!("OSL({layer})"), format!("OSL({layer})"))
            }
            0x5500..=0x551F => {
                let mods = (code & 0x1F) as u8;
                let name = mod_const_name(mods);
                KeycodeLabel::new(
                    code,
                    format!("OSM({name})"),
                    format!("OSM {}", mod_short_label(mods)),
                )
            }
            0x5800..=0x581F => {
                let layer = code - 0x5800;
                KeycodeLabel::new(code, format!("TT({layer})"), format!("TT({layer})"))
            }
            _ => {
                let hex = format!("0x{code:04X}");
                KeycodeLabel::new(code, hex.clone(), hex)
            }
        }
    }
}

fn mod_prefix_names(mods: u8) -> Vec<&'static str> {
    let right = (mods & 0x10) != 0;
    let mut parts = Vec::new();
    if (mods & 0x01) != 0 {
        parts.push(if right { "RCTL" } else { "LCTL" });
    }
    if (mods & 0x02) != 0 {
        parts.push(if right { "RSFT" } else { "LSFT" });
    }
    if (mods & 0x04) != 0 {
        parts.push(if right { "RALT" } else { "LALT" });
    }
    if (mods & 0x08) != 0 {
        parts.push(if right { "RGUI" } else { "LGUI" });
    }
    parts
}

fn format_mod_wrapper(mods: u8, inner_qmk: &str) -> String {
    match mods {
        0x01 => format!("LCTL({inner_qmk})"),
        0x02 => format!("LSFT({inner_qmk})"),
        0x04 => format!("LALT({inner_qmk})"),
        0x08 => format!("LGUI({inner_qmk})"),
        0x11 => format!("RCTL({inner_qmk})"),
        0x12 => format!("RSFT({inner_qmk})"),
        0x14 => format!("RALT({inner_qmk})"),
        0x18 => format!("RGUI({inner_qmk})"),
        0x03 => format!("C_S({inner_qmk})"),
        0x05 => format!("LCA({inner_qmk})"),
        0x06 => format!("LSA({inner_qmk})"),
        0x0A => format!("SGUI({inner_qmk})"),
        0x07 => format!("MEH({inner_qmk})"),
        0x0F => format!("HYPR({inner_qmk})"),
        _ => {
            let parts = mod_prefix_names(mods);
            if parts.is_empty() {
                inner_qmk.to_string()
            } else {
                let mut out = inner_qmk.to_string();
                for name in parts.into_iter().rev() {
                    out = format!("{name}({out})");
                }
                out
            }
        }
    }
}

fn format_mod_label(mods: u8, inner_label: &str) -> String {
    let tag = mod_short_label(mods);
    if tag.is_empty() {
        inner_label.to_string()
    } else {
        format!("{tag}+{inner_label}")
    }
}

fn mod_short_label(mods: u8) -> String {
    match mods {
        0x01 => "C".to_string(),
        0x02 => "S".to_string(),
        0x04 => "A".to_string(),
        0x08 => "G".to_string(),
        0x11 => "RC".to_string(),
        0x12 => "RS".to_string(),
        0x14 => "RA".to_string(),
        0x18 => "RG".to_string(),
        0x03 => "CS".to_string(),
        0x05 => "CA".to_string(),
        0x06 => "SA".to_string(),
        0x0A => "SG".to_string(),
        0x07 => "Meh".to_string(),
        0x0F => "Hypr".to_string(),
        _ => {
            let mut s = String::new();
            if (mods & 0x10) != 0 {
                s.push('R');
            }
            if (mods & 0x01) != 0 {
                s.push('C');
            }
            if (mods & 0x02) != 0 {
                s.push('S');
            }
            if (mods & 0x04) != 0 {
                s.push('A');
            }
            if (mods & 0x08) != 0 {
                s.push('G');
            }
            s
        }
    }
}

fn format_mod_tap(mods: u8, inner_qmk: &str, inner_label: &str) -> (String, String) {
    let (macro_name, short) = match mods {
        0x01 => ("LCTL_T", "C/"),
        0x02 => ("LSFT_T", "S/"),
        0x04 => ("LALT_T", "A/"),
        0x08 => ("LGUI_T", "G/"),
        0x11 => ("RCTL_T", "RC/"),
        0x12 => ("RSFT_T", "RS/"),
        0x14 => ("RALT_T", "RA/"),
        0x18 => ("RGUI_T", "RG/"),
        0x07 => ("MEH_T", "Meh/"),
        0x0F => ("ALL_T", "All/"),
        _ => {
            return (
                format!("MT(0x{mods:02X}, {inner_qmk})"),
                format!("MT/{inner_label}"),
            );
        }
    };
    (
        format!("{macro_name}({inner_qmk})"),
        format!("{short}{inner_label}"),
    )
}

fn mod_const_name(mods: u8) -> String {
    match mods {
        0x01 => "MOD_LCTL".to_string(),
        0x02 => "MOD_LSFT".to_string(),
        0x04 => "MOD_LALT".to_string(),
        0x08 => "MOD_LGUI".to_string(),
        0x11 => "MOD_RCTL".to_string(),
        0x12 => "MOD_RSFT".to_string(),
        0x14 => "MOD_RALT".to_string(),
        0x18 => "MOD_RGUI".to_string(),
        0x03 => "MOD_LCTL | MOD_LSFT".to_string(),
        0x05 => "MOD_LCTL | MOD_LALT".to_string(),
        0x06 => "MOD_LSFT | MOD_LALT".to_string(),
        0x07 => "MOD_MEH".to_string(),
        0x0F => "MOD_HYPR".to_string(),
        _ => format!("0x{mods:02X}"),
    }
}

/// Returns the unshifted printable ASCII character produced by a basic HID keycode, if any.
/// Used by the macro recorder optimizer to collapse typed letters into a single `Text` step.
pub fn basic_keycode_printable_char(code: u16) -> Option<char> {
    match code {
        0x0004..=0x001D => Some((b'a' + (code - 0x0004) as u8) as char), // KC_A..KC_Z
        0x001E..=0x0026 => Some((b'1' + (code - 0x001E) as u8) as char), // KC_1..KC_9
        0x0027 => Some('0'),
        0x002C => Some(' '),
        0x002D => Some('-'),
        0x002E => Some('='),
        0x002F => Some('['),
        0x0030 => Some(']'),
        0x0031 => Some('\\'),
        0x0033 => Some(';'),
        0x0034 => Some('\''),
        0x0035 => Some('`'),
        0x0036 => Some(','),
        0x0037 => Some('.'),
        0x0038 => Some('/'),
        _ => None,
    }
}

/// Builds the default categorized keycode palette catalog without keyboard-specific macro keys.
pub fn keycode_catalog(layer_count: u8) -> Vec<KeycodeCategory> {
    keycode_catalog_for_keyboard(layer_count, 0, VIAL_PROTOCOL_KEYCODES_V6)
}

/// Builds the full categorized keycode palette catalog including macro keys (`M0`..`M{N-1}`)
/// when the connected keyboard reports macro slots.
pub fn keycode_catalog_for_keyboard(
    layer_count: u8,
    macro_count: u8,
    vial_protocol: u32,
) -> Vec<KeycodeCategory> {
    keycode_catalog_full(layer_count, macro_count, 0, vial_protocol)
}

/// Builds the full categorized keycode palette catalog including macro (`M0..`)
/// and tap dance (`TD(0)..`) keys supported by the connected keyboard.
pub fn keycode_catalog_full(
    layer_count: u8,
    macro_count: u8,
    tap_dance_count: u8,
    vial_protocol: u32,
) -> Vec<KeycodeCategory> {
    let v6 = is_v6_protocol(vial_protocol);
    let layers = layer_count.clamp(1, MAX_LAYERS as u8);

    let mut basic = Vec::new();
    let mut fn_numpad = Vec::new();
    let mut media_mouse = Vec::new();
    let mut mods_tap = Vec::new();
    let mut quantum = Vec::new();

    for def in KEY_DEFS {
        if !v6 && (def.category == "quantum" || is_v6_only_mouse_code(def.code)) {
            continue;
        }
        let entry = KeycodeEntry {
            code: def.code,
            qmk_id: def.qmk_id.to_string(),
            label: def.label.to_string(),
            mac_label: def.mac_label.map(str::to_string),
            category: def.category.to_string(),
            aliases: def.aliases.iter().map(|s| (*s).to_string()).collect(),
        };
        match def.category {
            "basic" => basic.push(entry),
            "fn_numpad" => fn_numpad.push(entry),
            "media_mouse" => media_mouse.push(entry),
            "mods_tap" => mods_tap.push(entry),
            "quantum" => quantum.push(entry),
            _ => {}
        }
    }

    if !v6 {
        for def in MOUSE_DEFS_V5 {
            media_mouse.push(KeycodeEntry {
                code: def.code,
                qmk_id: def.qmk_id.to_string(),
                label: def.label.to_string(),
                mac_label: def.mac_label.map(str::to_string),
                category: def.category.to_string(),
                aliases: def.aliases.iter().map(|s| (*s).to_string()).collect(),
            });
        }
        for def in QUANTUM_DEFS_V5 {
            quantum.push(KeycodeEntry {
                code: def.code,
                qmk_id: def.qmk_id.to_string(),
                label: def.label.to_string(),
                mac_label: def.mac_label.map(str::to_string),
                category: def.category.to_string(),
                aliases: def.aliases.iter().map(|s| (*s).to_string()).collect(),
            });
        }
    }

    let osm_prefix = osm_base(vial_protocol);
    for &mask in OSM_PRESET_MODS {
        let code = osm_prefix | u16::from(mask & 0x1F);
        let decoded = decode_keycode_for_protocol(code, vial_protocol);
        mods_tap.push(KeycodeEntry {
            code,
            qmk_id: decoded.qmk_id,
            label: decoded.label,
            mac_label: None,
            category: "mods_tap".to_string(),
            aliases: Vec::new(),
        });
    }

    for &code in EXTRA_MOD_SHORTCUTS {
        let decoded = decode_keycode_for_protocol(code, vial_protocol);
        mods_tap.push(KeycodeEntry {
            code,
            qmk_id: decoded.qmk_id,
            label: decoded.label,
            mac_label: None,
            category: "mods_tap".to_string(),
            aliases: Vec::new(),
        });
    }

    let mt_prefix = mod_tap_base(vial_protocol);
    for &(mask, kc) in EXTRA_MOD_TAP_PRESETS {
        let code = mt_prefix | (u16::from(mask & 0x1F) << 8) | kc;
        let decoded = decode_keycode_for_protocol(code, vial_protocol);
        mods_tap.push(KeycodeEntry {
            code,
            qmk_id: decoded.qmk_id,
            label: decoded.label,
            mac_label: None,
            category: "mods_tap".to_string(),
            aliases: Vec::new(),
        });
    }

    // Dynamic layer-switching keys based on the connected keyboard's layer count and protocol.
    let mut layer_entries = Vec::new();
    let prefixes: &[(&str, u16, u8)] = if v6 {
        &[
            ("MO", 0x5220, layers),
            ("TO", 0x5200, layers),
            ("TG", 0x5260, layers),
            ("DF", 0x5240, layers),
            ("OSL", 0x5280, layers),
            ("TT", 0x52C0, layers),
        ]
    } else {
        &[
            ("MO", 0x5100, layers),
            ("TO", 0x5010, layers.min(16)),
            ("TG", 0x5300, layers),
            ("DF", 0x5200, layers),
            ("OSL", 0x5400, layers),
            ("TT", 0x5800, layers),
        ]
    };
    for &(prefix, base, count) in prefixes {
        for layer in 0..count {
            let code = base + u16::from(layer);
            layer_entries.push(KeycodeEntry {
                code,
                qmk_id: format!("{prefix}({layer})"),
                label: format!("{prefix}({layer})"),
                mac_label: None,
                category: "layers".to_string(),
                aliases: Vec::new(),
            });
        }
    }

    let mut categories = vec![
        KeycodeCategory {
            id: "basic".to_string(),
            name: "Basic".to_string(),
            keycodes: basic,
        },
        KeycodeCategory {
            id: "fn_numpad".to_string(),
            name: "Function & Numpad".to_string(),
            keycodes: fn_numpad,
        },
        KeycodeCategory {
            id: "layers".to_string(),
            name: "Layers".to_string(),
            keycodes: layer_entries,
        },
        KeycodeCategory {
            id: "media_mouse".to_string(),
            name: "Media & Mouse".to_string(),
            keycodes: media_mouse,
        },
        KeycodeCategory {
            id: "mods_tap".to_string(),
            name: "Modifiers & Tap".to_string(),
            keycodes: mods_tap,
        },
        KeycodeCategory {
            id: "quantum".to_string(),
            name: "Quantum & System".to_string(),
            keycodes: quantum,
        },
    ];

    if macro_count > 0 {
        let base = if vial_protocol >= VIAL_PROTOCOL_KEYCODES_V6 {
            QK_MACRO_V6
        } else {
            QK_MACRO_V5
        };
        let max_count = if vial_protocol >= VIAL_PROTOCOL_KEYCODES_V6 {
            u16::from(macro_count)
        } else {
            u16::from(macro_count).min(MAX_MACRO_INDEX_V5 + 1)
        };
        let macro_entries = (0..max_count)
            .map(|idx| KeycodeEntry {
                code: base + idx,
                qmk_id: format!("M{idx}"),
                label: format!("M{idx}"),
                mac_label: None,
                category: "macros".to_string(),
                aliases: vec![format!("MACRO{idx}"), format!("QK_MACRO_{idx}")],
            })
            .collect();
        categories.push(KeycodeCategory {
            id: "macros".to_string(),
            name: "Macros".to_string(),
            keycodes: macro_entries,
        });
    }

    if tap_dance_count > 0 {
        let td_entries = (0..u16::from(tap_dance_count))
            .map(|idx| KeycodeEntry {
                code: QK_TAP_DANCE + idx,
                qmk_id: format!("TD({idx})"),
                label: format!("TD({idx})"),
                mac_label: None,
                category: "tap_dance".to_string(),
                aliases: Vec::new(),
            })
            .collect();
        categories.push(KeycodeCategory {
            id: "tap_dance".to_string(),
            name: "Tap Dance".to_string(),
            keycodes: td_entries,
        });
    }

    categories
}
