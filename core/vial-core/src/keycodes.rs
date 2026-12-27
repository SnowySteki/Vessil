use serde::{Deserialize, Serialize};

/// Human-readable representation of a 16-bit QMK/Vial keycode.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeycodeLabel {
    pub code: u16,
    pub qmk_id: String,
    pub label: String,
}

impl KeycodeLabel {
    fn new(code: u16, qmk_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            code,
            qmk_id: qmk_id.into(),
            label: label.into(),
        }
    }
}

/// Decodes a 16-bit QMK/Vial keycode into its QMK identifier and a short display label.
///
/// Covers all standard basic HID keycodes (`0x0000`..=`0x00FF`) plus common QMK layer
/// keycodes (`TO`, `MO`, `DF`, `TG`, `OSL`, `TT`, `LT`). Anything outside those ranges
/// falls back cleanly to its hex value (`0xXXXX`).
pub fn decode_keycode(code: u16) -> KeycodeLabel {
    if let Some((qmk_id, label)) = lookup_basic(code) {
        return KeycodeLabel::new(code, qmk_id, label);
    }

    match code {
        // Layer tap: LT(layer, basic_kc) — bits 11..8 hold layer, bits 7..0 hold basic keycode
        0x4000..=0x4FFF => {
            let layer = (code >> 8) & 0x0F;
            let inner = code & 0x00FF;
            let inner_info = decode_keycode(inner);
            KeycodeLabel::new(
                code,
                format!("LT({layer}, {})", inner_info.qmk_id),
                format!("LT{layer} {}", inner_info.label),
            )
        }
        // QMK layer-switching ranges (verified from quantum/keycodes.h)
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
        0x52C0..=0x52DF => {
            let layer = code - 0x52C0;
            KeycodeLabel::new(code, format!("TT({layer})"), format!("TT({layer})"))
        }
        _ => {
            let hex = format!("0x{code:04X}");
            KeycodeLabel::new(code, hex.clone(), hex)
        }
    }
}

fn lookup_basic(code: u16) -> Option<(&'static str, &'static str)> {
    let pair = match code {
        0x0000 => ("KC_NO", ""),
        0x0001 => ("KC_TRNS", "▽"),

        // Letters A-Z
        0x0004 => ("KC_A", "A"),
        0x0005 => ("KC_B", "B"),
        0x0006 => ("KC_C", "C"),
        0x0007 => ("KC_D", "D"),
        0x0008 => ("KC_E", "E"),
        0x0009 => ("KC_F", "F"),
        0x000A => ("KC_G", "G"),
        0x000B => ("KC_H", "H"),
        0x000C => ("KC_I", "I"),
        0x000D => ("KC_J", "J"),
        0x000E => ("KC_K", "K"),
        0x000F => ("KC_L", "L"),
        0x0010 => ("KC_M", "M"),
        0x0011 => ("KC_N", "N"),
        0x0012 => ("KC_O", "O"),
        0x0013 => ("KC_P", "P"),
        0x0014 => ("KC_Q", "Q"),
        0x0015 => ("KC_R", "R"),
        0x0016 => ("KC_S", "S"),
        0x0017 => ("KC_T", "T"),
        0x0018 => ("KC_U", "U"),
        0x0019 => ("KC_V", "V"),
        0x001A => ("KC_W", "W"),
        0x001B => ("KC_X", "X"),
        0x001C => ("KC_Y", "Y"),
        0x001D => ("KC_Z", "Z"),

        // Number row 1-0
        0x001E => ("KC_1", "1"),
        0x001F => ("KC_2", "2"),
        0x0020 => ("KC_3", "3"),
        0x0021 => ("KC_4", "4"),
        0x0022 => ("KC_5", "5"),
        0x0023 => ("KC_6", "6"),
        0x0024 => ("KC_7", "7"),
        0x0025 => ("KC_8", "8"),
        0x0026 => ("KC_9", "9"),
        0x0027 => ("KC_0", "0"),

        // Editing & whitespace
        0x0028 => ("KC_ENT", "Enter"),
        0x0029 => ("KC_ESC", "Esc"),
        0x002A => ("KC_BSPC", "Bksp"),
        0x002B => ("KC_TAB", "Tab"),
        0x002C => ("KC_SPC", "Space"),
        0x002D => ("KC_MINS", "-"),
        0x002E => ("KC_EQL", "="),
        0x002F => ("KC_LBRC", "["),
        0x0030 => ("KC_RBRC", "]"),
        0x0031 => ("KC_BSLS", "\\"),
        0x0032 => ("KC_NUHS", "#"),
        0x0033 => ("KC_SCLN", ";"),
        0x0034 => ("KC_QUOT", "'"),
        0x0035 => ("KC_GRV", "`"),
        0x0036 => ("KC_COMM", ","),
        0x0037 => ("KC_DOT", "."),
        0x0038 => ("KC_SLSH", "/"),
        0x0039 => ("KC_CAPS", "Caps"),

        // Function keys F1-F12
        0x003A => ("KC_F1", "F1"),
        0x003B => ("KC_F2", "F2"),
        0x003C => ("KC_F3", "F3"),
        0x003D => ("KC_F4", "F4"),
        0x003E => ("KC_F5", "F5"),
        0x003F => ("KC_F6", "F6"),
        0x0040 => ("KC_F7", "F7"),
        0x0041 => ("KC_F8", "F8"),
        0x0042 => ("KC_F9", "F9"),
        0x0043 => ("KC_F10", "F10"),
        0x0044 => ("KC_F11", "F11"),
        0x0045 => ("KC_F12", "F12"),

        // Navigation & system
        0x0046 => ("KC_PSCR", "PrtSc"),
        0x0047 => ("KC_SCRL", "ScrLk"),
        0x0048 => ("KC_PAUS", "Pause"),
        0x0049 => ("KC_INS", "Ins"),
        0x004A => ("KC_HOME", "Home"),
        0x004B => ("KC_PGUP", "PgUp"),
        0x004C => ("KC_DEL", "Del"),
        0x004D => ("KC_END", "End"),
        0x004E => ("KC_PGDN", "PgDn"),
        0x004F => ("KC_RGHT", "→"),
        0x0050 => ("KC_LEFT", "←"),
        0x0051 => ("KC_DOWN", "↓"),
        0x0052 => ("KC_UP", "↑"),

        // Numpad
        0x0053 => ("KC_NUM", "NumLk"),
        0x0054 => ("KC_PSLS", "Num/"),
        0x0055 => ("KC_PAST", "Num*"),
        0x0056 => ("KC_PMNS", "Num-"),
        0x0057 => ("KC_PPLS", "Num+"),
        0x0058 => ("KC_PENT", "Num↵"),
        0x0059 => ("KC_P1", "Num1"),
        0x005A => ("KC_P2", "Num2"),
        0x005B => ("KC_P3", "Num3"),
        0x005C => ("KC_P4", "Num4"),
        0x005D => ("KC_P5", "Num5"),
        0x005E => ("KC_P6", "Num6"),
        0x005F => ("KC_P7", "Num7"),
        0x0060 => ("KC_P8", "Num8"),
        0x0061 => ("KC_P9", "Num9"),
        0x0062 => ("KC_P0", "Num0"),
        0x0063 => ("KC_PDOT", "Num."),
        0x0064 => ("KC_NUBS", "NUBS"),
        0x0065 => ("KC_APP", "Menu"),

        // Function keys F13-F24
        0x0068 => ("KC_F13", "F13"),
        0x0069 => ("KC_F14", "F14"),
        0x006A => ("KC_F15", "F15"),
        0x006B => ("KC_F16", "F16"),
        0x006C => ("KC_F17", "F17"),
        0x006D => ("KC_F18", "F18"),
        0x006E => ("KC_F19", "F19"),
        0x006F => ("KC_F20", "F20"),
        0x0070 => ("KC_F21", "F21"),
        0x0071 => ("KC_F22", "F22"),
        0x0072 => ("KC_F23", "F23"),
        0x0073 => ("KC_F24", "F24"),

        // Common media / consumer keys (QMK basic range)
        0x00A8 => ("KC_MUTE", "Mute"),
        0x00A9 => ("KC_VOLU", "Vol+"),
        0x00AA => ("KC_VOLD", "Vol-"),
        0x00AB => ("KC_MNXT", "Next"),
        0x00AC => ("KC_MPRV", "Prev"),
        0x00AD => ("KC_MSTP", "Stop"),
        0x00AE => ("KC_MPLY", "Play"),

        // Modifiers
        0x00E0 => ("KC_LCTL", "LCtrl"),
        0x00E1 => ("KC_LSFT", "LShift"),
        0x00E2 => ("KC_LALT", "LAlt"),
        0x00E3 => ("KC_LGUI", "LWin"),
        0x00E4 => ("KC_RCTL", "RCtrl"),
        0x00E5 => ("KC_RSFT", "RShift"),
        0x00E6 => ("KC_RALT", "RAlt"),
        0x00E7 => ("KC_RGUI", "RWin"),
        _ => return None,
    };
    Some(pair)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_basic_layer_and_fallback_keycodes() {
        assert_eq!(decode_keycode(0x0004).qmk_id, "KC_A");
        assert_eq!(decode_keycode(0x0001).label, "▽");
        assert_eq!(decode_keycode(0x5221).qmk_id, "MO(1)");
        assert_eq!(decode_keycode(0x412C).qmk_id, "LT(1, KC_SPC)");
        assert_eq!(decode_keycode(0x7E00).label, "0x7E00");
    }
}
