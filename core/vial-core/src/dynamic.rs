//! Vial dynamic entries: Tap Dance, Combos, Key Overrides, and Alt Repeat Key.
//!
//! All multi-byte fields inside dynamic entries are **little-endian**, matching `vial-kb/vial-gui`:
//! - Tap Dance: `<HHHHH` (10 bytes: on_tap, on_hold, on_double_tap, on_tap_hold, tapping_term)
//! - Combo: `<HHHHH` (10 bytes: key1, key2, key3, key4, output)
//! - Key Override: `<HHHBBBB` (10 bytes: trigger, replacement, layers, trigger_mods, negative_mod_mask, suppressed_mods, options)
//! - Alt Repeat Key: `<HHBB` (6 bytes: keycode, alt_keycode, allowed_mods, options)

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::VialError;
use crate::keycodes::{decode_keycode_for_protocol, parse_keycode_for_protocol, KeycodeLabel};
use crate::protocol::{MSG_LEN, VIAL_PROTOCOL_KEYCODES_V6};

// --- Key Override option bit flags ---
pub const KO_OPT_ACTIVATION_TRIGGER_DOWN: u8 = 1 << 0;
pub const KO_OPT_ACTIVATION_REQUIRED_MOD_DOWN: u8 = 1 << 1;
pub const KO_OPT_ACTIVATION_NEGATIVE_MOD_UP: u8 = 1 << 2;
pub const KO_OPT_ONE_MOD: u8 = 1 << 3;
pub const KO_OPT_NO_REREGISTER_TRIGGER: u8 = 1 << 4;
pub const KO_OPT_NO_UNREGISTER_ON_OTHER_KEY_DOWN: u8 = 1 << 5;
pub const KO_OPT_ENABLED: u8 = 1 << 7;

// --- Alt Repeat Key option bit flags ---
pub const AREP_OPT_DEFAULT_TO_THIS_ALT_KEY: u8 = 1 << 0;
pub const AREP_OPT_BIDIRECTIONAL: u8 = 1 << 1;
pub const AREP_OPT_IGNORE_MOD_HANDEDNESS: u8 = 1 << 2;
pub const AREP_OPT_ENABLED: u8 = 1 << 3;

/// Returns true if `code` is the firmware bootloader reset keycode for the given Vial protocol.
pub fn is_bootloader_keycode(code: u16, vial_protocol: u32) -> bool {
    if vial_protocol >= VIAL_PROTOCOL_KEYCODES_V6 {
        code == 0x7C00
    } else {
        code == 0x5C00
    }
}

/// Counts and optional feature flags returned by `DYNAMIC_VIAL_GET_NUMBER_OF_ENTRIES`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicCounts {
    pub tap_dance: u8,
    pub combo: u8,
    pub key_override: u8,
    pub alt_repeat_key: u8,
    pub caps_word: bool,
    pub layer_lock: bool,
}

pub fn parse_dynamic_counts(resp: &[u8; MSG_LEN]) -> DynamicCounts {
    let flags = resp[MSG_LEN - 1];
    DynamicCounts {
        tap_dance: resp[0],
        combo: resp[1],
        key_override: resp[2],
        alt_repeat_key: resp[3],
        caps_word: (flags & (1 << 0)) != 0,
        layer_lock: (flags & (1 << 1)) != 0,
    }
}

/// One Vial Tap Dance slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TapDanceEntry {
    pub on_tap: KeycodeLabel,
    pub on_hold: KeycodeLabel,
    pub on_double_tap: KeycodeLabel,
    pub on_tap_hold: KeycodeLabel,
    pub tapping_term: u16,
}

impl TapDanceEntry {
    pub fn empty(vial_protocol: u32) -> Self {
        let none = decode_keycode_for_protocol(0, vial_protocol);
        Self {
            on_tap: none.clone(),
            on_hold: none.clone(),
            on_double_tap: none.clone(),
            on_tap_hold: none,
            tapping_term: 200,
        }
    }

    pub fn from_packet(resp: &[u8; MSG_LEN], vial_protocol: u32) -> Result<Self, VialError> {
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard returned status {} reading Tap Dance entry",
                resp[0]
            )));
        }
        Ok(Self {
            on_tap: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[1], resp[2]]),
                vial_protocol,
            ),
            on_hold: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[3], resp[4]]),
                vial_protocol,
            ),
            on_double_tap: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[5], resp[6]]),
                vial_protocol,
            ),
            on_tap_hold: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[7], resp[8]]),
                vial_protocol,
            ),
            tapping_term: u16::from_le_bytes([resp[9], resp[10]]),
        })
    }

    pub fn to_bytes(&self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[0..2].copy_from_slice(&self.on_tap.code.to_le_bytes());
        out[2..4].copy_from_slice(&self.on_hold.code.to_le_bytes());
        out[4..6].copy_from_slice(&self.on_double_tap.code.to_le_bytes());
        out[6..8].copy_from_slice(&self.on_tap_hold.code.to_le_bytes());
        out[8..10].copy_from_slice(&self.tapping_term.to_le_bytes());
        out
    }

    pub fn has_bootloader(&self, vial_protocol: u32) -> bool {
        [
            self.on_tap.code,
            self.on_hold.code,
            self.on_double_tap.code,
            self.on_tap_hold.code,
        ]
        .into_iter()
        .any(|c| is_bootloader_keycode(c, vial_protocol))
    }

    pub fn normalized(&self, vial_protocol: u32) -> Self {
        Self {
            on_tap: decode_keycode_for_protocol(self.on_tap.code, vial_protocol),
            on_hold: decode_keycode_for_protocol(self.on_hold.code, vial_protocol),
            on_double_tap: decode_keycode_for_protocol(self.on_double_tap.code, vial_protocol),
            on_tap_hold: decode_keycode_for_protocol(self.on_tap_hold.code, vial_protocol),
            tapping_term: self.tapping_term,
        }
    }

    pub fn to_vil_value(&self) -> Value {
        json!([
            self.on_tap.qmk_id,
            self.on_hold.qmk_id,
            self.on_double_tap.qmk_id,
            self.on_tap_hold.qmk_id,
            self.tapping_term
        ])
    }

    pub fn from_vil_value(val: &Value, vial_protocol: u32) -> Result<Self, VialError> {
        let arr = val
            .as_array()
            .ok_or_else(|| VialError::InvalidBackup("Tap dance entry must be an array".into()))?;
        if arr.len() < 5 {
            return Err(VialError::InvalidBackup(
                "Tap dance entry must have 5 elements".into(),
            ));
        }
        let term = arr[4]
            .as_u64()
            .ok_or_else(|| {
                VialError::InvalidBackup("Tap dance tapping term must be a number".into())
            })?
            .min(u64::from(u16::MAX)) as u16;
        Ok(Self {
            on_tap: decode_keycode_for_protocol(
                parse_vil_kc(&arr[0], vial_protocol)?,
                vial_protocol,
            ),
            on_hold: decode_keycode_for_protocol(
                parse_vil_kc(&arr[1], vial_protocol)?,
                vial_protocol,
            ),
            on_double_tap: decode_keycode_for_protocol(
                parse_vil_kc(&arr[2], vial_protocol)?,
                vial_protocol,
            ),
            on_tap_hold: decode_keycode_for_protocol(
                parse_vil_kc(&arr[3], vial_protocol)?,
                vial_protocol,
            ),
            tapping_term: term,
        })
    }
}

/// One Vial Combo slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComboEntry {
    pub key1: KeycodeLabel,
    pub key2: KeycodeLabel,
    pub key3: KeycodeLabel,
    pub key4: KeycodeLabel,
    pub output: KeycodeLabel,
}

impl ComboEntry {
    pub fn empty(vial_protocol: u32) -> Self {
        let none = decode_keycode_for_protocol(0, vial_protocol);
        Self {
            key1: none.clone(),
            key2: none.clone(),
            key3: none.clone(),
            key4: none.clone(),
            output: none,
        }
    }

    pub fn from_packet(resp: &[u8; MSG_LEN], vial_protocol: u32) -> Result<Self, VialError> {
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard returned status {} reading Combo entry",
                resp[0]
            )));
        }
        Ok(Self {
            key1: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[1], resp[2]]),
                vial_protocol,
            ),
            key2: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[3], resp[4]]),
                vial_protocol,
            ),
            key3: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[5], resp[6]]),
                vial_protocol,
            ),
            key4: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[7], resp[8]]),
                vial_protocol,
            ),
            output: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[9], resp[10]]),
                vial_protocol,
            ),
        })
    }

    pub fn to_bytes(&self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[0..2].copy_from_slice(&self.key1.code.to_le_bytes());
        out[2..4].copy_from_slice(&self.key2.code.to_le_bytes());
        out[4..6].copy_from_slice(&self.key3.code.to_le_bytes());
        out[6..8].copy_from_slice(&self.key4.code.to_le_bytes());
        out[8..10].copy_from_slice(&self.output.code.to_le_bytes());
        out
    }

    pub fn has_bootloader(&self, vial_protocol: u32) -> bool {
        is_bootloader_keycode(self.output.code, vial_protocol)
    }

    pub fn normalized(&self, vial_protocol: u32) -> Self {
        Self {
            key1: decode_keycode_for_protocol(self.key1.code, vial_protocol),
            key2: decode_keycode_for_protocol(self.key2.code, vial_protocol),
            key3: decode_keycode_for_protocol(self.key3.code, vial_protocol),
            key4: decode_keycode_for_protocol(self.key4.code, vial_protocol),
            output: decode_keycode_for_protocol(self.output.code, vial_protocol),
        }
    }

    pub fn to_vil_value(&self) -> Value {
        json!([
            self.key1.qmk_id,
            self.key2.qmk_id,
            self.key3.qmk_id,
            self.key4.qmk_id,
            self.output.qmk_id
        ])
    }

    pub fn from_vil_value(val: &Value, vial_protocol: u32) -> Result<Self, VialError> {
        let arr = val
            .as_array()
            .ok_or_else(|| VialError::InvalidBackup("Combo entry must be an array".into()))?;
        if arr.len() < 5 {
            return Err(VialError::InvalidBackup(
                "Combo entry must have 5 elements".into(),
            ));
        }
        Ok(Self {
            key1: decode_keycode_for_protocol(parse_vil_kc(&arr[0], vial_protocol)?, vial_protocol),
            key2: decode_keycode_for_protocol(parse_vil_kc(&arr[1], vial_protocol)?, vial_protocol),
            key3: decode_keycode_for_protocol(parse_vil_kc(&arr[2], vial_protocol)?, vial_protocol),
            key4: decode_keycode_for_protocol(parse_vil_kc(&arr[3], vial_protocol)?, vial_protocol),
            output: decode_keycode_for_protocol(
                parse_vil_kc(&arr[4], vial_protocol)?,
                vial_protocol,
            ),
        })
    }
}

/// One Vial Key Override slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyOverrideEntry {
    pub trigger: KeycodeLabel,
    pub replacement: KeycodeLabel,
    pub layers: u16,
    pub trigger_mods: u8,
    pub negative_mod_mask: u8,
    pub suppressed_mods: u8,
    pub options: u8,
}

impl KeyOverrideEntry {
    pub fn empty(vial_protocol: u32) -> Self {
        let none = decode_keycode_for_protocol(0, vial_protocol);
        Self {
            trigger: none.clone(),
            replacement: none,
            layers: 0xFFFF,
            trigger_mods: 0,
            negative_mod_mask: 0,
            suppressed_mods: 0,
            options: 0,
        }
    }

    pub fn from_packet(resp: &[u8; MSG_LEN], vial_protocol: u32) -> Result<Self, VialError> {
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard returned status {} reading Key Override entry",
                resp[0]
            )));
        }
        Ok(Self {
            trigger: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[1], resp[2]]),
                vial_protocol,
            ),
            replacement: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[3], resp[4]]),
                vial_protocol,
            ),
            layers: u16::from_le_bytes([resp[5], resp[6]]),
            trigger_mods: resp[7],
            negative_mod_mask: resp[8],
            suppressed_mods: resp[9],
            options: resp[10],
        })
    }

    pub fn to_bytes(&self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[0..2].copy_from_slice(&self.trigger.code.to_le_bytes());
        out[2..4].copy_from_slice(&self.replacement.code.to_le_bytes());
        out[4..6].copy_from_slice(&self.layers.to_le_bytes());
        out[6] = self.trigger_mods;
        out[7] = self.negative_mod_mask;
        out[8] = self.suppressed_mods;
        out[9] = self.options;
        out
    }

    pub fn has_bootloader(&self, vial_protocol: u32) -> bool {
        is_bootloader_keycode(self.replacement.code, vial_protocol)
    }

    pub fn normalized(&self, vial_protocol: u32) -> Self {
        Self {
            trigger: decode_keycode_for_protocol(self.trigger.code, vial_protocol),
            replacement: decode_keycode_for_protocol(self.replacement.code, vial_protocol),
            layers: self.layers,
            trigger_mods: self.trigger_mods,
            negative_mod_mask: self.negative_mod_mask,
            suppressed_mods: self.suppressed_mods,
            options: self.options,
        }
    }

    pub fn to_vil_value(&self) -> Value {
        json!({
            "trigger": self.trigger.qmk_id,
            "replacement": self.replacement.qmk_id,
            "layers": self.layers,
            "trigger_mods": self.trigger_mods,
            "negative_mod_mask": self.negative_mod_mask,
            "suppressed_mods": self.suppressed_mods,
            "options": self.options
        })
    }

    pub fn from_vil_value(val: &Value, vial_protocol: u32) -> Result<Self, VialError> {
        let obj = val.as_object().ok_or_else(|| {
            VialError::InvalidBackup("Key override entry must be an object".into())
        })?;
        let trigger = obj
            .get("trigger")
            .map(|v| parse_vil_kc(v, vial_protocol))
            .transpose()?
            .unwrap_or(0);
        let replacement = obj
            .get("replacement")
            .map(|v| parse_vil_kc(v, vial_protocol))
            .transpose()?
            .unwrap_or(0);
        Ok(Self {
            trigger: decode_keycode_for_protocol(trigger, vial_protocol),
            replacement: decode_keycode_for_protocol(replacement, vial_protocol),
            layers: parse_vil_u16_field(obj.get("layers"), "layers")?,
            trigger_mods: parse_vil_u8_field(obj.get("trigger_mods"), "trigger_mods")?,
            negative_mod_mask: parse_vil_u8_field(
                obj.get("negative_mod_mask"),
                "negative_mod_mask",
            )?,
            suppressed_mods: parse_vil_u8_field(obj.get("suppressed_mods"), "suppressed_mods")?,
            options: parse_vil_u8_field(obj.get("options"), "options")?,
        })
    }
}

/// One Vial Alt Repeat Key slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltRepeatKeyEntry {
    pub keycode: KeycodeLabel,
    pub alt_keycode: KeycodeLabel,
    pub allowed_mods: u8,
    pub options: u8,
}

impl AltRepeatKeyEntry {
    pub fn empty(vial_protocol: u32) -> Self {
        let none = decode_keycode_for_protocol(0, vial_protocol);
        Self {
            keycode: none.clone(),
            alt_keycode: none,
            allowed_mods: 0,
            options: 0,
        }
    }

    pub fn from_packet(resp: &[u8; MSG_LEN], vial_protocol: u32) -> Result<Self, VialError> {
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard returned status {} reading Alt Repeat Key entry",
                resp[0]
            )));
        }
        Ok(Self {
            keycode: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[1], resp[2]]),
                vial_protocol,
            ),
            alt_keycode: decode_keycode_for_protocol(
                u16::from_le_bytes([resp[3], resp[4]]),
                vial_protocol,
            ),
            allowed_mods: resp[5],
            options: resp[6],
        })
    }

    pub fn to_bytes(&self) -> [u8; 6] {
        let mut out = [0u8; 6];
        out[0..2].copy_from_slice(&self.keycode.code.to_le_bytes());
        out[2..4].copy_from_slice(&self.alt_keycode.code.to_le_bytes());
        out[4] = self.allowed_mods;
        out[5] = self.options;
        out
    }

    pub fn has_bootloader(&self, vial_protocol: u32) -> bool {
        is_bootloader_keycode(self.keycode.code, vial_protocol)
            || is_bootloader_keycode(self.alt_keycode.code, vial_protocol)
    }

    pub fn normalized(&self, vial_protocol: u32) -> Self {
        Self {
            keycode: decode_keycode_for_protocol(self.keycode.code, vial_protocol),
            alt_keycode: decode_keycode_for_protocol(self.alt_keycode.code, vial_protocol),
            allowed_mods: self.allowed_mods,
            options: self.options,
        }
    }

    pub fn to_vil_value(&self) -> Value {
        json!({
            "keycode": self.keycode.qmk_id,
            "alt_keycode": self.alt_keycode.qmk_id,
            "allowed_mods": self.allowed_mods,
            "options": self.options
        })
    }

    pub fn from_vil_value(val: &Value, vial_protocol: u32) -> Result<Self, VialError> {
        let obj = val.as_object().ok_or_else(|| {
            VialError::InvalidBackup("Alt repeat key entry must be an object".into())
        })?;
        let keycode = obj
            .get("keycode")
            .map(|v| parse_vil_kc(v, vial_protocol))
            .transpose()?
            .unwrap_or(0);
        let alt_keycode = obj
            .get("alt_keycode")
            .map(|v| parse_vil_kc(v, vial_protocol))
            .transpose()?
            .unwrap_or(0);
        Ok(Self {
            keycode: decode_keycode_for_protocol(keycode, vial_protocol),
            alt_keycode: decode_keycode_for_protocol(alt_keycode, vial_protocol),
            allowed_mods: parse_vil_u8_field(obj.get("allowed_mods"), "allowed_mods")?,
            options: parse_vil_u8_field(obj.get("options"), "options")?,
        })
    }
}

fn parse_vil_u8_field(val: Option<&Value>, field: &str) -> Result<u8, VialError> {
    let Some(v) = val else {
        return Ok(0);
    };
    let n = v.as_u64().ok_or_else(|| {
        VialError::InvalidBackup(format!("{field} must be a non-negative integer"))
    })?;
    u8::try_from(n).map_err(|_| {
        VialError::InvalidBackup(format!("{field} value {n} is out of range (0..=255)"))
    })
}

fn parse_vil_u16_field(val: Option<&Value>, field: &str) -> Result<u16, VialError> {
    let Some(v) = val else {
        return Ok(0);
    };
    let n = v.as_u64().ok_or_else(|| {
        VialError::InvalidBackup(format!("{field} must be a non-negative integer"))
    })?;
    u16::try_from(n).map_err(|_| {
        VialError::InvalidBackup(format!("{field} value {n} is out of range (0..=65535)"))
    })
}

fn parse_vil_kc(val: &Value, vial_protocol: u32) -> Result<u16, VialError> {
    match val {
        Value::Null => Ok(0),
        Value::Number(n) => n
            .as_u64()
            .filter(|&u| u <= u64::from(u16::MAX))
            .map(|u| u as u16)
            .ok_or_else(|| VialError::InvalidBackup(format!("Invalid numeric keycode: {val}"))),
        Value::String(s) => parse_keycode_for_protocol(s, vial_protocol),
        _ => Err(VialError::InvalidBackup(format!(
            "Invalid keycode entry: {val}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_entries_round_trip_binary_and_vil() {
        let td = TapDanceEntry {
            on_tap: decode_keycode_for_protocol(0x002C, 6),
            on_hold: decode_keycode_for_protocol(0x00E1, 6),
            on_double_tap: decode_keycode_for_protocol(0x0028, 6),
            on_tap_hold: decode_keycode_for_protocol(0x0000, 6),
            tapping_term: 225,
        };
        let mut resp = [0u8; MSG_LEN];
        resp[1..11].copy_from_slice(&td.to_bytes());
        assert_eq!(TapDanceEntry::from_packet(&resp, 6).unwrap(), td);
        assert_eq!(
            TapDanceEntry::from_vil_value(&td.to_vil_value(), 6).unwrap(),
            td
        );

        let combo = ComboEntry {
            key1: decode_keycode_for_protocol(0x0014, 6),
            key2: decode_keycode_for_protocol(0x001A, 6),
            key3: decode_keycode_for_protocol(0x0000, 6),
            key4: decode_keycode_for_protocol(0x0000, 6),
            output: decode_keycode_for_protocol(0x0029, 6),
        };
        let mut c_resp = [0u8; MSG_LEN];
        c_resp[1..11].copy_from_slice(&combo.to_bytes());
        assert_eq!(ComboEntry::from_packet(&c_resp, 6).unwrap(), combo);
        assert_eq!(
            ComboEntry::from_vil_value(&combo.to_vil_value(), 6).unwrap(),
            combo
        );

        let ko = KeyOverrideEntry {
            trigger: decode_keycode_for_protocol(0x002A, 6),
            replacement: decode_keycode_for_protocol(0x004C, 6),
            layers: 0x00FF,
            trigger_mods: 0x02,
            negative_mod_mask: 0x01,
            suppressed_mods: 0x02,
            options: KO_OPT_ENABLED | KO_OPT_ACTIVATION_TRIGGER_DOWN,
        };
        let mut k_resp = [0u8; MSG_LEN];
        k_resp[1..11].copy_from_slice(&ko.to_bytes());
        assert_eq!(KeyOverrideEntry::from_packet(&k_resp, 6).unwrap(), ko);
        assert_eq!(
            KeyOverrideEntry::from_vil_value(&ko.to_vil_value(), 6).unwrap(),
            ko
        );

        let arep = AltRepeatKeyEntry {
            keycode: decode_keycode_for_protocol(0x0004, 6),
            alt_keycode: decode_keycode_for_protocol(0x0005, 6),
            allowed_mods: 0x03,
            options: AREP_OPT_ENABLED | AREP_OPT_BIDIRECTIONAL,
        };
        let mut a_resp = [0u8; MSG_LEN];
        a_resp[1..7].copy_from_slice(&arep.to_bytes());
        assert_eq!(AltRepeatKeyEntry::from_packet(&a_resp, 6).unwrap(), arep);
        assert_eq!(
            AltRepeatKeyEntry::from_vil_value(&arep.to_vil_value(), 6).unwrap(),
            arep
        );
    }
}
