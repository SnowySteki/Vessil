use serde::{Deserialize, Serialize};

use crate::error::VialError;
use crate::protocol::{MAX_LAYERS, VIAL_PROTOCOL_KEYCODES_V6};

/// Base keycode for Vial macro keys (`M0`, `M1`, ...) on Vial protocol v5 and earlier.
pub const QK_MACRO_V5: u16 = 0x5F12;
/// Base keycode for Vial macro keys (`M0`, `M1`, ...) on Vial protocol v6 and newer.
pub const QK_MACRO_V6: u16 = 0x7700;
/// Base keycode for Vial tap dance keys (`TD(0)`, `TD(1)`, ...) on v5 and v6.
pub const QK_TAP_DANCE: u16 = 0x5700;
/// Highest valid macro index on Vial v5 so it does not overlap `QK_KB` (`0x5F80`).
const MAX_MACRO_INDEX_V5: u16 = 0x5F7F - QK_MACRO_V5;
/// Maximum modifier-wrapper nesting depth when parsing keycode strings (prevents stack overflow).
const MAX_KEYCODE_NESTING: usize = 8;
/// Maximum length of a single keycode expression string.
const MAX_KEYCODE_EXPR_LEN: usize = 256;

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

/// Static table entry for basic, media, mouse, and quantum keycodes.
struct KeyDef {
    code: u16,
    qmk_id: &'static str,
    label: &'static str,
    mac_label: Option<&'static str>,
    category: &'static str,
    aliases: &'static [&'static str],
}

const KEY_DEFS: &[KeyDef] = &[
    // --- Special / Basic ---
    KeyDef {
        code: 0x0000,
        qmk_id: "KC_NO",
        label: "None",
        mac_label: None,
        category: "basic",
        aliases: &["XXXXXXX", "NO"],
    },
    KeyDef {
        code: 0x0001,
        qmk_id: "KC_TRNS",
        label: "▽",
        mac_label: None,
        category: "basic",
        aliases: &["_______", "KC_TRANSPARENT", "TRNS"],
    },
    // --- Letters A-Z ---
    KeyDef {
        code: 0x0004,
        qmk_id: "KC_A",
        label: "A",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0005,
        qmk_id: "KC_B",
        label: "B",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0006,
        qmk_id: "KC_C",
        label: "C",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0007,
        qmk_id: "KC_D",
        label: "D",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0008,
        qmk_id: "KC_E",
        label: "E",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0009,
        qmk_id: "KC_F",
        label: "F",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000A,
        qmk_id: "KC_G",
        label: "G",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000B,
        qmk_id: "KC_H",
        label: "H",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000C,
        qmk_id: "KC_I",
        label: "I",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000D,
        qmk_id: "KC_J",
        label: "J",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000E,
        qmk_id: "KC_K",
        label: "K",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x000F,
        qmk_id: "KC_L",
        label: "L",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0010,
        qmk_id: "KC_M",
        label: "M",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0011,
        qmk_id: "KC_N",
        label: "N",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0012,
        qmk_id: "KC_O",
        label: "O",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0013,
        qmk_id: "KC_P",
        label: "P",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0014,
        qmk_id: "KC_Q",
        label: "Q",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0015,
        qmk_id: "KC_R",
        label: "R",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0016,
        qmk_id: "KC_S",
        label: "S",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0017,
        qmk_id: "KC_T",
        label: "T",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0018,
        qmk_id: "KC_U",
        label: "U",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0019,
        qmk_id: "KC_V",
        label: "V",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x001A,
        qmk_id: "KC_W",
        label: "W",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x001B,
        qmk_id: "KC_X",
        label: "X",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x001C,
        qmk_id: "KC_Y",
        label: "Y",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x001D,
        qmk_id: "KC_Z",
        label: "Z",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    // --- Number row 1-0 ---
    KeyDef {
        code: 0x001E,
        qmk_id: "KC_1",
        label: "1",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x001F,
        qmk_id: "KC_2",
        label: "2",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0020,
        qmk_id: "KC_3",
        label: "3",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0021,
        qmk_id: "KC_4",
        label: "4",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0022,
        qmk_id: "KC_5",
        label: "5",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0023,
        qmk_id: "KC_6",
        label: "6",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0024,
        qmk_id: "KC_7",
        label: "7",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0025,
        qmk_id: "KC_8",
        label: "8",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0026,
        qmk_id: "KC_9",
        label: "9",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0027,
        qmk_id: "KC_0",
        label: "0",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    // --- Editing, whitespace, punctuation ---
    KeyDef {
        code: 0x0028,
        qmk_id: "KC_ENT",
        label: "Enter",
        mac_label: Some("↩"),
        category: "basic",
        aliases: &["KC_ENTER"],
    },
    KeyDef {
        code: 0x0029,
        qmk_id: "KC_ESC",
        label: "Esc",
        mac_label: None,
        category: "basic",
        aliases: &["KC_ESCAPE"],
    },
    KeyDef {
        code: 0x002A,
        qmk_id: "KC_BSPC",
        label: "Bksp",
        mac_label: Some("⌫"),
        category: "basic",
        aliases: &["KC_BSPACE", "KC_BACKSPACE"],
    },
    KeyDef {
        code: 0x002B,
        qmk_id: "KC_TAB",
        label: "Tab",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x002C,
        qmk_id: "KC_SPC",
        label: "Space",
        mac_label: None,
        category: "basic",
        aliases: &["KC_SPACE"],
    },
    KeyDef {
        code: 0x002D,
        qmk_id: "KC_MINS",
        label: "-",
        mac_label: None,
        category: "basic",
        aliases: &["KC_MINUS"],
    },
    KeyDef {
        code: 0x002E,
        qmk_id: "KC_EQL",
        label: "=",
        mac_label: None,
        category: "basic",
        aliases: &["KC_EQUAL"],
    },
    KeyDef {
        code: 0x002F,
        qmk_id: "KC_LBRC",
        label: "[",
        mac_label: None,
        category: "basic",
        aliases: &["KC_LBRACKET"],
    },
    KeyDef {
        code: 0x0030,
        qmk_id: "KC_RBRC",
        label: "]",
        mac_label: None,
        category: "basic",
        aliases: &["KC_RBRACKET"],
    },
    KeyDef {
        code: 0x0031,
        qmk_id: "KC_BSLS",
        label: "\\",
        mac_label: None,
        category: "basic",
        aliases: &["KC_BSLASH"],
    },
    KeyDef {
        code: 0x0032,
        qmk_id: "KC_NUHS",
        label: "#",
        mac_label: None,
        category: "basic",
        aliases: &["KC_NONUS_HASH"],
    },
    KeyDef {
        code: 0x0033,
        qmk_id: "KC_SCLN",
        label: ";",
        mac_label: None,
        category: "basic",
        aliases: &["KC_SCOLON"],
    },
    KeyDef {
        code: 0x0034,
        qmk_id: "KC_QUOT",
        label: "'",
        mac_label: None,
        category: "basic",
        aliases: &["KC_QUOTE"],
    },
    KeyDef {
        code: 0x0035,
        qmk_id: "KC_GRV",
        label: "`",
        mac_label: None,
        category: "basic",
        aliases: &["KC_GRAVE"],
    },
    KeyDef {
        code: 0x0036,
        qmk_id: "KC_COMM",
        label: ",",
        mac_label: None,
        category: "basic",
        aliases: &["KC_COMMA"],
    },
    KeyDef {
        code: 0x0037,
        qmk_id: "KC_DOT",
        label: ".",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0038,
        qmk_id: "KC_SLSH",
        label: "/",
        mac_label: None,
        category: "basic",
        aliases: &["KC_SLASH"],
    },
    KeyDef {
        code: 0x0039,
        qmk_id: "KC_CAPS",
        label: "Caps",
        mac_label: None,
        category: "basic",
        aliases: &["KC_CAPSLOCK", "KC_CLCK"],
    },
    KeyDef {
        code: 0x0046,
        qmk_id: "KC_PSCR",
        label: "PrtSc",
        mac_label: None,
        category: "basic",
        aliases: &["KC_PSCREEN"],
    },
    KeyDef {
        code: 0x0047,
        qmk_id: "KC_SCRL",
        label: "ScrLk",
        mac_label: None,
        category: "basic",
        aliases: &["KC_SCROLLLOCK", "KC_SLCK"],
    },
    KeyDef {
        code: 0x0048,
        qmk_id: "KC_PAUS",
        label: "Pause",
        mac_label: None,
        category: "basic",
        aliases: &["KC_PAUSE"],
    },
    KeyDef {
        code: 0x0049,
        qmk_id: "KC_INS",
        label: "Ins",
        mac_label: None,
        category: "basic",
        aliases: &["KC_INSERT"],
    },
    KeyDef {
        code: 0x004A,
        qmk_id: "KC_HOME",
        label: "Home",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x004B,
        qmk_id: "KC_PGUP",
        label: "PgUp",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x004C,
        qmk_id: "KC_DEL",
        label: "Del",
        mac_label: None,
        category: "basic",
        aliases: &["KC_DELETE"],
    },
    KeyDef {
        code: 0x004D,
        qmk_id: "KC_END",
        label: "End",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x004E,
        qmk_id: "KC_PGDN",
        label: "PgDn",
        mac_label: None,
        category: "basic",
        aliases: &["KC_PGDOWN"],
    },
    KeyDef {
        code: 0x004F,
        qmk_id: "KC_RGHT",
        label: "→",
        mac_label: None,
        category: "basic",
        aliases: &["KC_RIGHT"],
    },
    KeyDef {
        code: 0x0050,
        qmk_id: "KC_LEFT",
        label: "←",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0051,
        qmk_id: "KC_DOWN",
        label: "↓",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0052,
        qmk_id: "KC_UP",
        label: "↑",
        mac_label: None,
        category: "basic",
        aliases: &[],
    },
    KeyDef {
        code: 0x0064,
        qmk_id: "KC_NUBS",
        label: "NUBS",
        mac_label: None,
        category: "basic",
        aliases: &["KC_NONUS_BSLASH"],
    },
    KeyDef {
        code: 0x0065,
        qmk_id: "KC_APP",
        label: "Menu",
        mac_label: None,
        category: "basic",
        aliases: &["KC_APPLICATION"],
    },
    // --- Modifiers ---
    KeyDef {
        code: 0x00E0,
        qmk_id: "KC_LCTL",
        label: "LCtrl",
        mac_label: Some("⌃ Ctrl"),
        category: "mods_tap",
        aliases: &["KC_LCTRL"],
    },
    KeyDef {
        code: 0x00E1,
        qmk_id: "KC_LSFT",
        label: "LShift",
        mac_label: Some("⇧ Shift"),
        category: "mods_tap",
        aliases: &["KC_LSHIFT"],
    },
    KeyDef {
        code: 0x00E2,
        qmk_id: "KC_LALT",
        label: "LAlt",
        mac_label: Some("⌥ Opt"),
        category: "mods_tap",
        aliases: &["KC_LOPT"],
    },
    KeyDef {
        code: 0x00E3,
        qmk_id: "KC_LGUI",
        label: "LWin",
        mac_label: Some("⌘ Cmd"),
        category: "mods_tap",
        aliases: &["KC_LCMD", "KC_LWIN"],
    },
    KeyDef {
        code: 0x00E4,
        qmk_id: "KC_RCTL",
        label: "RCtrl",
        mac_label: Some("⌃ Ctrl"),
        category: "mods_tap",
        aliases: &["KC_RCTRL"],
    },
    KeyDef {
        code: 0x00E5,
        qmk_id: "KC_RSFT",
        label: "RShift",
        mac_label: Some("⇧ Shift"),
        category: "mods_tap",
        aliases: &["KC_RSHIFT"],
    },
    KeyDef {
        code: 0x00E6,
        qmk_id: "KC_RALT",
        label: "RAlt",
        mac_label: Some("⌥ Opt"),
        category: "mods_tap",
        aliases: &["KC_ROPT", "KC_ALGR"],
    },
    KeyDef {
        code: 0x00E7,
        qmk_id: "KC_RGUI",
        label: "RWin",
        mac_label: Some("⌘ Cmd"),
        category: "mods_tap",
        aliases: &["KC_RCMD", "KC_RWIN"],
    },
    // --- Function keys F1-F24 ---
    KeyDef {
        code: 0x003A,
        qmk_id: "KC_F1",
        label: "F1",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x003B,
        qmk_id: "KC_F2",
        label: "F2",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x003C,
        qmk_id: "KC_F3",
        label: "F3",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x003D,
        qmk_id: "KC_F4",
        label: "F4",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x003E,
        qmk_id: "KC_F5",
        label: "F5",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x003F,
        qmk_id: "KC_F6",
        label: "F6",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0040,
        qmk_id: "KC_F7",
        label: "F7",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0041,
        qmk_id: "KC_F8",
        label: "F8",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0042,
        qmk_id: "KC_F9",
        label: "F9",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0043,
        qmk_id: "KC_F10",
        label: "F10",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0044,
        qmk_id: "KC_F11",
        label: "F11",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0045,
        qmk_id: "KC_F12",
        label: "F12",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0068,
        qmk_id: "KC_F13",
        label: "F13",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0069,
        qmk_id: "KC_F14",
        label: "F14",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006A,
        qmk_id: "KC_F15",
        label: "F15",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006B,
        qmk_id: "KC_F16",
        label: "F16",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006C,
        qmk_id: "KC_F17",
        label: "F17",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006D,
        qmk_id: "KC_F18",
        label: "F18",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006E,
        qmk_id: "KC_F19",
        label: "F19",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x006F,
        qmk_id: "KC_F20",
        label: "F20",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0070,
        qmk_id: "KC_F21",
        label: "F21",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0071,
        qmk_id: "KC_F22",
        label: "F22",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0072,
        qmk_id: "KC_F23",
        label: "F23",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0073,
        qmk_id: "KC_F24",
        label: "F24",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    // --- Numpad ---
    KeyDef {
        code: 0x0053,
        qmk_id: "KC_NUM",
        label: "NumLk",
        mac_label: None,
        category: "fn_numpad",
        aliases: &["KC_NUMLOCK", "KC_NLCK"],
    },
    KeyDef {
        code: 0x0054,
        qmk_id: "KC_PSLS",
        label: "Num/",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0055,
        qmk_id: "KC_PAST",
        label: "Num*",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0056,
        qmk_id: "KC_PMNS",
        label: "Num-",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0057,
        qmk_id: "KC_PPLS",
        label: "Num+",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0058,
        qmk_id: "KC_PENT",
        label: "Num↵",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0059,
        qmk_id: "KC_P1",
        label: "Num1",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005A,
        qmk_id: "KC_P2",
        label: "Num2",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005B,
        qmk_id: "KC_P3",
        label: "Num3",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005C,
        qmk_id: "KC_P4",
        label: "Num4",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005D,
        qmk_id: "KC_P5",
        label: "Num5",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005E,
        qmk_id: "KC_P6",
        label: "Num6",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x005F,
        qmk_id: "KC_P7",
        label: "Num7",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0060,
        qmk_id: "KC_P8",
        label: "Num8",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0061,
        qmk_id: "KC_P9",
        label: "Num9",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0062,
        qmk_id: "KC_P0",
        label: "Num0",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    KeyDef {
        code: 0x0063,
        qmk_id: "KC_PDOT",
        label: "Num.",
        mac_label: None,
        category: "fn_numpad",
        aliases: &[],
    },
    // --- Media & Consumer keys (0x00A5..=0x00BE) ---
    KeyDef {
        code: 0x00A5,
        qmk_id: "KC_PWR",
        label: "Power",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_SYSTEM_POWER"],
    },
    KeyDef {
        code: 0x00A6,
        qmk_id: "KC_SLEP",
        label: "Sleep",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_SYSTEM_SLEEP"],
    },
    KeyDef {
        code: 0x00A7,
        qmk_id: "KC_WAKE",
        label: "Wake",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_SYSTEM_WAKE"],
    },
    KeyDef {
        code: 0x00A8,
        qmk_id: "KC_MUTE",
        label: "Mute",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_AUDIO_MUTE"],
    },
    KeyDef {
        code: 0x00A9,
        qmk_id: "KC_VOLU",
        label: "Vol+",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_AUDIO_VOL_UP"],
    },
    KeyDef {
        code: 0x00AA,
        qmk_id: "KC_VOLD",
        label: "Vol-",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_AUDIO_VOL_DOWN"],
    },
    KeyDef {
        code: 0x00AB,
        qmk_id: "KC_MNXT",
        label: "Next",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_NEXT_TRACK"],
    },
    KeyDef {
        code: 0x00AC,
        qmk_id: "KC_MPRV",
        label: "Prev",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_PREV_TRACK"],
    },
    KeyDef {
        code: 0x00AD,
        qmk_id: "KC_MSTP",
        label: "Stop",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_STOP"],
    },
    KeyDef {
        code: 0x00AE,
        qmk_id: "KC_MPLY",
        label: "Play",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_PLAY_PAUSE"],
    },
    KeyDef {
        code: 0x00AF,
        qmk_id: "KC_MSEL",
        label: "Media",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_SELECT"],
    },
    KeyDef {
        code: 0x00B0,
        qmk_id: "KC_EJCT",
        label: "Eject",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_EJECT"],
    },
    KeyDef {
        code: 0x00B1,
        qmk_id: "KC_MAIL",
        label: "Mail",
        mac_label: None,
        category: "media_mouse",
        aliases: &[],
    },
    KeyDef {
        code: 0x00B2,
        qmk_id: "KC_CALC",
        label: "Calc",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_CALCULATOR"],
    },
    KeyDef {
        code: 0x00B3,
        qmk_id: "KC_MYCM",
        label: "My PC",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MY_COMPUTER"],
    },
    KeyDef {
        code: 0x00B4,
        qmk_id: "KC_WSCH",
        label: "Search",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_SEARCH"],
    },
    KeyDef {
        code: 0x00B5,
        qmk_id: "KC_WHOM",
        label: "WWW Home",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_HOME"],
    },
    KeyDef {
        code: 0x00B6,
        qmk_id: "KC_WBAK",
        label: "Back",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_BACK"],
    },
    KeyDef {
        code: 0x00B7,
        qmk_id: "KC_WFWD",
        label: "Fwd",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_FORWARD"],
    },
    KeyDef {
        code: 0x00B8,
        qmk_id: "KC_WSTP",
        label: "WWW Stop",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_STOP"],
    },
    KeyDef {
        code: 0x00B9,
        qmk_id: "KC_WREF",
        label: "Refresh",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_REFRESH"],
    },
    KeyDef {
        code: 0x00BA,
        qmk_id: "KC_WFAV",
        label: "Fav",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_WWW_FAVORITES"],
    },
    KeyDef {
        code: 0x00BB,
        qmk_id: "KC_MFFD",
        label: "FFwd",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_FAST_FORWARD"],
    },
    KeyDef {
        code: 0x00BC,
        qmk_id: "KC_MRWD",
        label: "Rew",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MEDIA_REWIND"],
    },
    KeyDef {
        code: 0x00BD,
        qmk_id: "KC_BRIU",
        label: "Bright+",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_BRIGHTNESS_UP"],
    },
    KeyDef {
        code: 0x00BE,
        qmk_id: "KC_BRID",
        label: "Bright-",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_BRIGHTNESS_DOWN"],
    },
    // --- Mouse keys (0x00CD..=0x00DF) ---
    KeyDef {
        code: 0x00CD,
        qmk_id: "KC_MS_U",
        label: "Mouse ↑",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_UP"],
    },
    KeyDef {
        code: 0x00CE,
        qmk_id: "KC_MS_D",
        label: "Mouse ↓",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_DOWN"],
    },
    KeyDef {
        code: 0x00CF,
        qmk_id: "KC_MS_L",
        label: "Mouse ←",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_LEFT"],
    },
    KeyDef {
        code: 0x00D0,
        qmk_id: "KC_MS_R",
        label: "Mouse →",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_RIGHT"],
    },
    KeyDef {
        code: 0x00D1,
        qmk_id: "KC_BTN1",
        label: "Btn 1",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN1"],
    },
    KeyDef {
        code: 0x00D2,
        qmk_id: "KC_BTN2",
        label: "Btn 2",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN2"],
    },
    KeyDef {
        code: 0x00D3,
        qmk_id: "KC_BTN3",
        label: "Btn 3",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN3"],
    },
    KeyDef {
        code: 0x00D4,
        qmk_id: "KC_BTN4",
        label: "Btn 4",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN4"],
    },
    KeyDef {
        code: 0x00D5,
        qmk_id: "KC_BTN5",
        label: "Btn 5",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN5"],
    },
    KeyDef {
        code: 0x00D9,
        qmk_id: "KC_WH_U",
        label: "Wheel ↑",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_UP"],
    },
    KeyDef {
        code: 0x00DA,
        qmk_id: "KC_WH_D",
        label: "Wheel ↓",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_DOWN"],
    },
    KeyDef {
        code: 0x00DB,
        qmk_id: "KC_WH_L",
        label: "Wheel ←",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_LEFT"],
    },
    KeyDef {
        code: 0x00DC,
        qmk_id: "KC_WH_R",
        label: "Wheel →",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_RIGHT"],
    },
    KeyDef {
        code: 0x00DD,
        qmk_id: "KC_ACL0",
        label: "Mouse A0",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL0"],
    },
    KeyDef {
        code: 0x00DE,
        qmk_id: "KC_ACL1",
        label: "Mouse A1",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL1"],
    },
    KeyDef {
        code: 0x00DF,
        qmk_id: "KC_ACL2",
        label: "Mouse A2",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL2"],
    },
    // --- Quantum / System (QMK v6) ---
    KeyDef {
        code: 0x7C00,
        qmk_id: "QK_BOOT",
        label: "Bootloader",
        mac_label: None,
        category: "quantum",
        aliases: &["RESET", "QK_BOOTLOADER"],
    },
    KeyDef {
        code: 0x7C01,
        qmk_id: "QK_RBT",
        label: "Reboot",
        mac_label: None,
        category: "quantum",
        aliases: &["QK_REBOOT"],
    },
    KeyDef {
        code: 0x7C03,
        qmk_id: "EE_CLR",
        label: "EE Clear",
        mac_label: None,
        category: "quantum",
        aliases: &["EEP_RST"],
    },
    KeyDef {
        code: 0x7C16,
        qmk_id: "QK_GESC",
        label: "Grave Esc",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_GESC"],
    },
    KeyDef {
        code: 0x7C1A,
        qmk_id: "SC_LSPO",
        label: "LSPO (",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_LSPO"],
    },
    KeyDef {
        code: 0x7C1B,
        qmk_id: "SC_RSPC",
        label: "RSPC )",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_RSPC"],
    },
    KeyDef {
        code: 0x7C73,
        qmk_id: "CW_TOGG",
        label: "CapsWord",
        mac_label: None,
        category: "quantum",
        aliases: &[],
    },
    KeyDef {
        code: 0x7C79,
        qmk_id: "QK_REP",
        label: "Repeat",
        mac_label: None,
        category: "quantum",
        aliases: &["QK_REPEAT_KEY"],
    },
    KeyDef {
        code: 0x7C7A,
        qmk_id: "QK_AREP",
        label: "Alt Rep",
        mac_label: None,
        category: "quantum",
        aliases: &["QK_ALT_REPEAT_KEY"],
    },
    KeyDef {
        code: 0x7011,
        qmk_id: "NK_ON",
        label: "NKRO On",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_NKRO_ON", "MAGIC_HOST_NKRO"],
    },
    KeyDef {
        code: 0x7012,
        qmk_id: "NK_OFF",
        label: "NKRO Off",
        mac_label: None,
        category: "quantum",
        aliases: &["MAGIC_UNHOST_NKRO"],
    },
    KeyDef {
        code: 0x7013,
        qmk_id: "NK_TOGG",
        label: "NKRO",
        mac_label: None,
        category: "quantum",
        aliases: &["MAGIC_TOGGLE_NKRO"],
    },
];

/// Vial v5 (`vial_protocol < 6`) mouse key definitions (replaced by `0x00CD..=0x00DF` in v6).
const MOUSE_DEFS_V5: &[KeyDef] = &[
    KeyDef {
        code: 0x00F0,
        qmk_id: "KC_MS_U",
        label: "Mouse ↑",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_UP"],
    },
    KeyDef {
        code: 0x00F1,
        qmk_id: "KC_MS_D",
        label: "Mouse ↓",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_DOWN"],
    },
    KeyDef {
        code: 0x00F2,
        qmk_id: "KC_MS_L",
        label: "Mouse ←",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_LEFT"],
    },
    KeyDef {
        code: 0x00F3,
        qmk_id: "KC_MS_R",
        label: "Mouse →",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_RIGHT"],
    },
    KeyDef {
        code: 0x00F4,
        qmk_id: "KC_BTN1",
        label: "Btn 1",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN1"],
    },
    KeyDef {
        code: 0x00F5,
        qmk_id: "KC_BTN2",
        label: "Btn 2",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN2"],
    },
    KeyDef {
        code: 0x00F6,
        qmk_id: "KC_BTN3",
        label: "Btn 3",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN3"],
    },
    KeyDef {
        code: 0x00F7,
        qmk_id: "KC_BTN4",
        label: "Btn 4",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN4"],
    },
    KeyDef {
        code: 0x00F8,
        qmk_id: "KC_BTN5",
        label: "Btn 5",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_BTN5"],
    },
    KeyDef {
        code: 0x00F9,
        qmk_id: "KC_WH_U",
        label: "Wheel ↑",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_UP"],
    },
    KeyDef {
        code: 0x00FA,
        qmk_id: "KC_WH_D",
        label: "Wheel ↓",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_DOWN"],
    },
    KeyDef {
        code: 0x00FB,
        qmk_id: "KC_WH_L",
        label: "Wheel ←",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_LEFT"],
    },
    KeyDef {
        code: 0x00FC,
        qmk_id: "KC_WH_R",
        label: "Wheel →",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_WH_RIGHT"],
    },
    KeyDef {
        code: 0x00FD,
        qmk_id: "KC_ACL0",
        label: "Mouse A0",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL0"],
    },
    KeyDef {
        code: 0x00FE,
        qmk_id: "KC_ACL1",
        label: "Mouse A1",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL1"],
    },
    KeyDef {
        code: 0x00FF,
        qmk_id: "KC_ACL2",
        label: "Mouse A2",
        mac_label: None,
        category: "media_mouse",
        aliases: &["KC_MS_ACCEL2"],
    },
];

/// Vial v5 (`vial_protocol < 6`) quantum/magic key definitions.
const QUANTUM_DEFS_V5: &[KeyDef] = &[
    KeyDef {
        code: 0x5C00,
        qmk_id: "QK_BOOT",
        label: "Bootloader",
        mac_label: None,
        category: "quantum",
        aliases: &["RESET", "QK_BOOTLOADER"],
    },
    KeyDef {
        code: 0x5CDF,
        qmk_id: "EE_CLR",
        label: "EE Clear",
        mac_label: None,
        category: "quantum",
        aliases: &["EEP_RST", "QK_CLEAR_EEPROM"],
    },
    KeyDef {
        code: 0x5C16,
        qmk_id: "QK_GESC",
        label: "Grave Esc",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_GESC"],
    },
    KeyDef {
        code: 0x5CD7,
        qmk_id: "SC_LSPO",
        label: "LSPO (",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_LSPO"],
    },
    KeyDef {
        code: 0x5CD8,
        qmk_id: "SC_RSPC",
        label: "RSPC )",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_RSPC"],
    },
    KeyDef {
        code: 0x5C09,
        qmk_id: "NK_ON",
        label: "NKRO On",
        mac_label: None,
        category: "quantum",
        aliases: &["KC_NKRO_ON", "MAGIC_HOST_NKRO"],
    },
    KeyDef {
        code: 0x5C12,
        qmk_id: "NK_OFF",
        label: "NKRO Off",
        mac_label: None,
        category: "quantum",
        aliases: &["MAGIC_UNHOST_NKRO"],
    },
    KeyDef {
        code: 0x5C14,
        qmk_id: "NK_TOGG",
        label: "NKRO",
        mac_label: None,
        category: "quantum",
        aliases: &["MAGIC_TOGGLE_NKRO"],
    },
];

/// Modifier masks shown as One-Shot Mod presets in the palette (encoded per v5/v6 base).
const OSM_PRESET_MODS: &[u8] = &[0x01, 0x02, 0x04, 0x08, 0x11, 0x12, 0x14, 0x18];

/// Common shortcut presets (identical in v5 and v6).
const EXTRA_MOD_SHORTCUTS: &[u16] = &[
    0x0106, // LCTL(KC_C)
    0x0119, // LCTL(KC_V)
    0x011B, // LCTL(KC_X)
    0x011D, // LCTL(KC_Z)
    0x0104, // LCTL(KC_A)
    0x0116, // LCTL(KC_S)
    0x032B, // C_S(KC_TAB)
    0x074C, // MEH(KC_DEL)
    0x0F2C, // HYPR(KC_SPC)
];

/// Common Mod-Tap presets as `(mod_mask, basic_keycode)` encoded per v5/v6 base.
const EXTRA_MOD_TAP_PRESETS: &[(u8, u16)] = &[
    (0x01, 0x002C), // LCTL_T(KC_SPC)
    (0x02, 0x002C), // LSFT_T(KC_SPC)
    (0x04, 0x002C), // LALT_T(KC_SPC)
    (0x08, 0x002C), // LGUI_T(KC_SPC)
    (0x01, 0x0029), // LCTL_T(KC_ESC)
    (0x01, 0x002B), // LCTL_T(KC_TAB)
    (0x02, 0x0028), // LSFT_T(KC_ENT)
];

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_basic_layer_and_fallback_keycodes() {
        assert_eq!(decode_keycode(0x0004).qmk_id, "KC_A");
        assert_eq!(decode_keycode(0x0001).label, "▽");
        assert_eq!(decode_keycode(0x00E3).mac_label.as_deref(), Some("⌘ Cmd"));
        assert_eq!(decode_keycode(0x5221).qmk_id, "MO(1)");
        assert_eq!(decode_keycode(0x412C).qmk_id, "LT(1, KC_SPC)");
        assert_eq!(decode_keycode(0x0106).qmk_id, "LCTL(KC_C)");
        assert_eq!(decode_keycode(0x212C).qmk_id, "LCTL_T(KC_SPC)");
        assert_eq!(decode_keycode(0x52A2).qmk_id, "OSM(MOD_LSFT)");
        assert_eq!(decode_keycode(0x7011).qmk_id, "NK_ON");
        assert_eq!(decode_keycode(0x7012).qmk_id, "NK_OFF");
        assert_eq!(decode_keycode(0x7013).qmk_id, "NK_TOGG");
        assert_eq!(decode_keycode(0x7C1A).qmk_id, "SC_LSPO");
        assert_eq!(decode_keycode(0x7C1B).qmk_id, "SC_RSPC");
        assert_eq!(decode_keycode(0x7C00).qmk_id, "QK_BOOT");
        assert_eq!(decode_keycode(0x00BE).qmk_id, "KC_BRID");
        assert_eq!(decode_keycode(0x00CD).qmk_id, "KC_MS_U");
        assert_eq!(decode_keycode(0x1004).qmk_id, "0x1004");
        assert_eq!(decode_keycode(0x7E00).label, "0x7E00");
    }

    #[test]
    fn parses_any_keycode_expressions_and_aliases() {
        assert_eq!(parse_keycode("KC_A").unwrap(), 0x0004);
        assert_eq!(parse_keycode("  kc_bspace ").unwrap(), 0x002A);
        assert_eq!(parse_keycode("0x0029").unwrap(), 0x0029);
        assert_eq!(parse_keycode("41").unwrap(), 41);
        assert_eq!(parse_keycode("MO(2)").unwrap(), 0x5222);
        assert_eq!(parse_keycode("LT(1, KC_SPC)").unwrap(), 0x412C);
        assert_eq!(parse_keycode("LCTL(KC_C)").unwrap(), 0x0106);
        assert_eq!(parse_keycode("LCTL(LSFT(KC_C))").unwrap(), 0x0306);
        assert_eq!(parse_keycode("RCS(KC_TAB)").unwrap(), 0x132B);
        assert_eq!(parse_keycode("LCS(KC_TAB)").unwrap(), 0x032B);
        assert_eq!(parse_keycode("LCTL_T(KC_SPC)").unwrap(), 0x212C);
        assert_eq!(parse_keycode("OSM(MOD_LSFT)").unwrap(), 0x52A2);
        assert_eq!(parse_keycode("NK_ON").unwrap(), 0x7011);
        assert_eq!(parse_keycode("NK_OFF").unwrap(), 0x7012);
        assert_eq!(parse_keycode("NK_TOGG").unwrap(), 0x7013);
        assert_eq!(parse_keycode("SC_LSPO").unwrap(), 0x7C1A);
        assert_eq!(parse_keycode("SC_RSPC").unwrap(), 0x7C1B);
        assert_eq!(parse_keycode("QK_BOOT").unwrap(), 0x7C00);
        assert_eq!(parse_keycode("RESET").unwrap(), 0x7C00);
        assert_eq!(parse_keycode("_______").unwrap(), 0x0001);
        assert_eq!(parse_keycode("XXXXXXX").unwrap(), 0x0000);
        assert!(parse_keycode("MAGIC_NO_GUI").is_err());
        assert!(parse_keycode("KC_DOES_NOT_EXIST").is_err());
        assert!(parse_keycode("").is_err());
        assert!(parse_keycode("LT(20, KC_SPC)").is_err());
        // Deeply nested modifiers must error instead of overflowing the stack.
        let deep = format!("{}KC_A{}", "C(".repeat(64), ")".repeat(64));
        assert!(parse_keycode(&deep).is_err());
    }

    #[test]
    fn vial_v5_layer_quantum_mouse_and_mod_tap_keycodes() {
        assert_eq!(decode_keycode_for_protocol(0x5011, 5).qmk_id, "TO(1)");
        assert_eq!(decode_keycode_for_protocol(0x5101, 5).qmk_id, "MO(1)");
        assert_eq!(decode_keycode_for_protocol(0x5200, 5).qmk_id, "DF(0)");
        assert_eq!(decode_keycode_for_protocol(0x5302, 5).qmk_id, "TG(2)");
        assert_eq!(decode_keycode_for_protocol(0x5401, 5).qmk_id, "OSL(1)");
        assert_eq!(
            decode_keycode_for_protocol(0x5502, 5).qmk_id,
            "OSM(MOD_LSFT)"
        );
        assert_eq!(decode_keycode_for_protocol(0x5803, 5).qmk_id, "TT(3)");
        assert_eq!(
            decode_keycode_for_protocol(0x612C, 5).qmk_id,
            "LCTL_T(KC_SPC)"
        );
        assert_eq!(decode_keycode_for_protocol(0x00F0, 5).qmk_id, "KC_MS_U");
        assert_eq!(decode_keycode_for_protocol(0x5C00, 5).qmk_id, "QK_BOOT");
        assert_eq!(decode_keycode_for_protocol(0x5CDF, 5).qmk_id, "EE_CLR");

        assert_eq!(parse_keycode_for_protocol("MO(1)", 5).unwrap(), 0x5101);
        assert_eq!(parse_keycode_for_protocol("TO(1)", 5).unwrap(), 0x5011);
        assert_eq!(parse_keycode_for_protocol("DF(0)", 5).unwrap(), 0x5200);
        assert_eq!(
            parse_keycode_for_protocol("OSM(MOD_LSFT)", 5).unwrap(),
            0x5502
        );
        assert_eq!(
            parse_keycode_for_protocol("LCTL_T(KC_SPC)", 5).unwrap(),
            0x612C
        );
        assert_eq!(parse_keycode_for_protocol("KC_MS_U", 5).unwrap(), 0x00F0);
        assert_eq!(parse_keycode_for_protocol("RESET", 5).unwrap(), 0x5C00);
        assert_eq!(parse_keycode_for_protocol("EEP_RST", 5).unwrap(), 0x5CDF);
        assert_eq!(parse_keycode_for_protocol("NK_ON", 5).unwrap(), 0x5C09);
        assert_eq!(parse_keycode_for_protocol("NK_OFF", 5).unwrap(), 0x5C12);
        assert_eq!(parse_keycode_for_protocol("NK_TOGG", 5).unwrap(), 0x5C14);
        assert_eq!(parse_keycode_for_protocol("SC_LSPO", 5).unwrap(), 0x5CD7);
        assert_eq!(parse_keycode_for_protocol("SC_RSPC", 5).unwrap(), 0x5CD8);

        let v5_cats = keycode_catalog_full(2, 4, 2, 5);
        let mods = v5_cats.iter().find(|c| c.id == "mods_tap").unwrap();
        assert!(mods.keycodes.iter().any(|k| k.code == 0x5502));
        assert!(mods.keycodes.iter().any(|k| k.code == 0x612C));
        let layers = v5_cats.iter().find(|c| c.id == "layers").unwrap();
        assert!(layers
            .keycodes
            .iter()
            .any(|k| k.qmk_id == "MO(1)" && k.code == 0x5101));
        assert!(layers
            .keycodes
            .iter()
            .any(|k| k.qmk_id == "TO(1)" && k.code == 0x5011));
    }

    #[test]
    fn catalog_contains_expected_categories_and_mac_labels() {
        let cats = keycode_catalog(4);
        assert_eq!(cats.len(), 6);
        let mods = cats.iter().find(|c| c.id == "mods_tap").unwrap();
        let gui = mods
            .keycodes
            .iter()
            .find(|k| k.qmk_id == "KC_LGUI")
            .unwrap();
        assert_eq!(gui.mac_label.as_deref(), Some("⌘ Cmd"));
        let layers = cats.iter().find(|c| c.id == "layers").unwrap();
        assert_eq!(layers.keycodes.len(), 6 * 4);
    }

    #[test]
    fn macro_keycodes_support_v5_and_v6_protocols() {
        assert_eq!(decode_keycode_for_protocol(0x7700, 6).qmk_id, "M0");
        assert_eq!(decode_keycode_for_protocol(0x770F, 6).qmk_id, "M15");
        assert_eq!(decode_keycode_for_protocol(0x5F12, 5).qmk_id, "M0");
        assert_eq!(decode_keycode_for_protocol(0x5F21, 5).qmk_id, "M15");

        assert_eq!(parse_keycode_for_protocol("M0", 6).unwrap(), 0x7700);
        assert_eq!(parse_keycode_for_protocol("m15", 6).unwrap(), 0x770F);
        assert_eq!(parse_keycode_for_protocol("MACRO2", 6).unwrap(), 0x7702);
        assert_eq!(parse_keycode_for_protocol("QK_MACRO_3", 6).unwrap(), 0x7703);

        assert_eq!(parse_keycode_for_protocol("M0", 5).unwrap(), 0x5F12);
        assert_eq!(parse_keycode_for_protocol("M15", 5).unwrap(), 0x5F21);
        assert!(parse_keycode_for_protocol("M200", 5).is_err());

        let v6_cats = keycode_catalog_for_keyboard(2, 8, 6);
        assert_eq!(v6_cats.len(), 7);
        let macros = v6_cats.iter().find(|c| c.id == "macros").unwrap();
        assert_eq!(macros.keycodes.len(), 8);
        assert_eq!(macros.keycodes[0].code, 0x7700);

        let v5_cats = keycode_catalog_for_keyboard(2, 4, 5);
        let v5_macros = v5_cats.iter().find(|c| c.id == "macros").unwrap();
        assert_eq!(v5_macros.keycodes[0].code, 0x5F12);

        assert_eq!(basic_keycode_printable_char(0x0004), Some('a'));
        assert_eq!(basic_keycode_printable_char(0x002C), Some(' '));
        assert_eq!(basic_keycode_printable_char(0x0027), Some('0'));
        assert_eq!(basic_keycode_printable_char(0x0028), None); // Enter
    }

    #[test]
    fn tap_dance_and_repeat_keycodes_round_trip() {
        assert_eq!(decode_keycode_for_protocol(0x5700, 6).qmk_id, "TD(0)");
        assert_eq!(decode_keycode_for_protocol(0x570F, 5).qmk_id, "TD(15)");
        assert_eq!(parse_keycode_for_protocol("TD(0)", 6).unwrap(), 0x5700);
        assert_eq!(parse_keycode_for_protocol("td(12)", 5).unwrap(), 0x570C);
        assert_eq!(parse_keycode_for_protocol("QK_REP", 6).unwrap(), 0x7C79);
        assert_eq!(parse_keycode_for_protocol("QK_AREP", 6).unwrap(), 0x7C7A);

        let full = keycode_catalog_full(2, 4, 3, 6);
        assert_eq!(full.len(), 8);
        let td_cat = full.iter().find(|c| c.id == "tap_dance").unwrap();
        assert_eq!(td_cat.keycodes.len(), 3);
        assert_eq!(td_cat.keycodes[0].code, 0x5700);
    }
}
