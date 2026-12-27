//! QMK Settings schema and little-endian value encoding/decoding.
//!
//! Matches `vial-kb/vial-gui`'s bundled `qmk_settings.json` (7 tabs, QSIDs 1..=27).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::error::VialError;

/// One tab of QMK firmware settings shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QmkSettingsTab {
    pub name: String,
    pub fields: Vec<QmkSettingsField>,
}

/// One boolean (bit flag) or integer setting field belonging to a QSID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QmkSettingsField {
    pub qsid: u16,
    #[serde(rename = "type")]
    pub field_type: String,
    pub title: String,
    #[serde(default = "default_width")]
    pub width: u8,
    #[serde(default)]
    pub bit: u8,
    #[serde(default)]
    pub min: Option<i64>,
    #[serde(default)]
    pub max: Option<i64>,
}

fn default_width() -> u8 {
    1
}

/// Exact upstream Vial `qmk_settings.json` schema bundled cleanly into `vial-core`.
const QMK_SETTINGS_JSON: &str = r#"{
    "tabs": [
        {
            "name": "Magic",
            "fields": [
                { "type": "boolean", "title": "Swap Caps Lock and Left Control", "qsid": 21, "width": 4, "bit": 0 },
                { "type": "boolean", "title": "Treat Caps Lock as Control", "qsid": 21, "width": 4, "bit": 1 },
                { "type": "boolean", "title": "Swap Left Alt and GUI", "qsid": 21, "width": 4, "bit": 2 },
                { "type": "boolean", "title": "Swap Right Alt and GUI", "qsid": 21, "width": 4, "bit": 3 },
                { "type": "boolean", "title": "Disable the GUI keys", "qsid": 21, "width": 4, "bit": 4 },
                { "type": "boolean", "title": "Swap ` and Escape", "qsid": 21, "width": 4, "bit": 5 },
                { "type": "boolean", "title": "Swap \\ and Backspace", "qsid": 21, "width": 4, "bit": 6 },
                { "type": "boolean", "title": "Enable N-key rollover", "qsid": 21, "width": 4, "bit": 7 },
                { "type": "boolean", "title": "Swap Left Control and GUI", "qsid": 21, "width": 4, "bit": 8 },
                { "type": "boolean", "title": "Swap Right Control and GUI", "qsid": 21, "width": 4, "bit": 9 }
            ]
        },
        {
            "name": "Grave Escape",
            "fields": [
                { "type": "boolean", "title": "Always send Escape if Alt is pressed", "qsid": 1, "bit": 0 },
                { "type": "boolean", "title": "Always send Escape if Control is pressed", "qsid": 1, "bit": 1 },
                { "type": "boolean", "title": "Always send Escape if GUI is pressed", "qsid": 1, "bit": 2 },
                { "type": "boolean", "title": "Always send Escape if Shift is pressed", "qsid": 1, "bit": 3 }
            ]
        },
        {
            "name": "Tap-Hold",
            "fields": [
                { "type": "integer", "title": "Tapping Term", "qsid": 7, "min": 0, "max": 10000, "width": 2 },
                { "type": "boolean", "title": "Permissive Hold", "qsid": 8, "bit": 0 },
                { "type": "boolean", "title": "Ignore Mod Tap Interrupt", "qsid": 8, "bit": 1 },
                { "type": "boolean", "title": "Tapping Force Hold", "qsid": 8, "bit": 2 },
                { "type": "boolean", "title": "Retro Tapping", "qsid": 8, "bit": 3 },
                { "type": "boolean", "title": "Permissive Hold", "qsid": 22 },
                { "type": "boolean", "title": "Hold On Other Key Press", "qsid": 23 },
                { "type": "boolean", "title": "Retro Tapping", "qsid": 24 },
                { "type": "integer", "title": "Quick Tap Term", "qsid": 25, "min": 0, "max": 10000, "width": 2 },
                { "type": "integer", "title": "Tap Code Delay", "qsid": 18, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Tap Hold Caps Delay", "qsid": 19, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Tapping Toggle", "qsid": 20, "min": 0, "max": 100, "width": 1 },
                { "type": "boolean", "title": "Chordal Hold", "qsid": 26 },
                { "type": "integer", "title": "Flow Tap", "qsid": 27, "min": 0, "max": 10000, "width": 2 }
            ]
        },
        {
            "name": "Auto Shift",
            "fields": [
                { "type": "boolean", "title": "Enable", "qsid": 3, "bit": 0 },
                { "type": "boolean", "title": "Enable for modifiers", "qsid": 3, "bit": 1 },
                { "type": "integer", "title": "Timeout", "qsid": 4, "min": 0, "max": 1000, "width": 2 },
                { "type": "boolean", "title": "Do not Auto Shift special keys", "qsid": 3, "bit": 2 },
                { "type": "boolean", "title": "Do not Auto Shift numeric keys", "qsid": 3, "bit": 3 },
                { "type": "boolean", "title": "Do not Auto Shift alpha characters", "qsid": 3, "bit": 4 },
                { "type": "boolean", "title": "Enable keyrepeat", "qsid": 3, "bit": 5 },
                { "type": "boolean", "title": "Disable keyrepeat when timeout is exceeded", "qsid": 3, "bit": 6 }
            ]
        },
        {
            "name": "Combo",
            "fields": [
                { "type": "integer", "title": "Time out period for combos", "qsid": 2, "min": 0, "max": 10000, "width": 2 }
            ]
        },
        {
            "name": "One Shot Keys",
            "fields": [
                { "type": "integer", "title": "Tapping this number of times holds the key until tapped once again", "qsid": 5, "min": 0, "max": 50, "width": 1 },
                { "type": "integer", "title": "Time (in ms) before the one shot key is released", "qsid": 6, "min": 0, "max": 60000, "width": 2 }
            ]
        },
        {
            "name": "Mouse keys",
            "fields": [
                { "type": "integer", "title": "Delay between pressing a movement key and cursor movement", "qsid": 9, "min": 0, "max": 10000, "width": 2 },
                { "type": "integer", "title": "Time between cursor movements in milliseconds", "qsid": 10, "min": 0, "max": 10000, "width": 2 },
                { "type": "integer", "title": "Step size", "qsid": 11, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Maximum cursor speed at which acceleration stops", "qsid": 12, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Time until maximum cursor speed is reached", "qsid": 13, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Delay between pressing a wheel key and wheel movement", "qsid": 14, "min": 0, "max": 10000, "width": 2 },
                { "type": "integer", "title": "Time between wheel movements", "qsid": 15, "min": 0, "max": 10000, "width": 2 },
                { "type": "integer", "title": "Maximum number of scroll steps per scroll action", "qsid": 16, "min": 0, "max": 1000, "width": 2 },
                { "type": "integer", "title": "Time until maximum scroll speed is reached", "qsid": 17, "min": 0, "max": 1000, "width": 2 }
            ]
        }
    ]
}"#;

#[derive(Deserialize)]
struct SchemaRoot {
    tabs: Vec<QmkSettingsTab>,
}

/// Returns the full list of supported QMK Settings tabs and fields (parsed once and cached).
pub fn qmk_settings_schema() -> Vec<QmkSettingsTab> {
    schema_ref().to_vec()
}

fn schema_ref() -> &'static [QmkSettingsTab] {
    static SCHEMA: OnceLock<Vec<QmkSettingsTab>> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let parsed: SchemaRoot = serde_json::from_str(QMK_SETTINGS_JSON)
            .expect("bundled qmk_settings.json must be valid");
        parsed.tabs
    })
}

/// Returns the byte width (`1`, `2`, or `4`) of a known QSID, or `None` if unsupported.
pub fn qsid_width(qsid: u16) -> Option<usize> {
    for tab in schema_ref() {
        for field in &tab.fields {
            if field.qsid == qsid {
                return Some(usize::from(field.width.max(1)));
            }
        }
    }
    None
}

/// Encodes a setting value into little-endian bytes sized to the QSID's schema width.
pub fn encode_qsid_value(qsid: u16, value: u32) -> Result<Vec<u8>, VialError> {
    let width = qsid_width(qsid)
        .ok_or_else(|| VialError::Unsupported(format!("Unsupported QMK setting ID {qsid}")))?;
    let max_for_width: u32 = match width {
        1 => u32::from(u8::MAX),
        2 => u32::from(u16::MAX),
        4 => u32::MAX,
        _ => {
            return Err(VialError::Protocol(format!(
                "Unsupported QMK setting width {width} for QSID {qsid}"
            )));
        }
    };
    if value > max_for_width {
        return Err(VialError::Protocol(format!(
            "Value {value} exceeds maximum {max_for_width} for QMK setting {qsid} ({width}-byte field)"
        )));
    }
    let le = value.to_le_bytes();
    Ok(le[..width].to_vec())
}

/// Decodes little-endian bytes received from firmware for a known QSID.
pub fn decode_qsid_value(qsid: u16, raw: &[u8]) -> Result<u32, VialError> {
    let width = qsid_width(qsid)
        .ok_or_else(|| VialError::Unsupported(format!("Unsupported QMK setting ID {qsid}")))?;
    if raw.len() < width || width > 4 {
        return Err(VialError::Protocol(format!(
            "Not enough bytes for QSID {qsid}: expected {width}, got {}",
            raw.len()
        )));
    }
    let mut buf = [0u8; 4];
    buf[..width].copy_from_slice(&raw[..width]);
    Ok(u32::from_le_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_and_codec_round_trip() {
        let tabs = qmk_settings_schema();
        assert_eq!(tabs.len(), 7);
        assert_eq!(qsid_width(7), Some(2));
        assert_eq!(qsid_width(21), Some(4));
        assert_eq!(qsid_width(1), Some(1));
        assert_eq!(qsid_width(999), None);

        let bytes = encode_qsid_value(7, 250).unwrap();
        assert_eq!(bytes, 250u16.to_le_bytes());
        assert_eq!(decode_qsid_value(7, &bytes).unwrap(), 250);

        let magic = encode_qsid_value(21, 0x0080).unwrap();
        assert_eq!(magic.len(), 4);
        assert_eq!(decode_qsid_value(21, &magic).unwrap(), 0x0080);

        // Out-of-range values for 1-byte and 2-byte fields must be rejected instead of truncated.
        assert!(encode_qsid_value(1, 300).is_err());
        assert!(encode_qsid_value(7, 70_000).is_err());
    }
}
