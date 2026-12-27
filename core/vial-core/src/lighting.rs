//! Keyboard lighting support: QMK Backlight, QMK RGBLight (underglow), and VialRGB.
//!
//! Matches `vial-kb/vial-gui`'s verified effect tables and packet byte order:
//! - QMK Backlight & RGBLight use big-endian/single-byte VIA lighting commands.
//! - VialRGB uses little-endian 16-bit version, mode, and supported-effect IDs.

use serde::{Deserialize, Serialize};

/// Metadata for a single lighting effect option shown in the UI dropdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingEffectInfo {
    pub id: u16,
    pub name: String,
    pub uses_color: bool,
}

/// QMK single-color switch backlight state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacklightState {
    pub brightness: u8,
    pub breathing: bool,
}

/// QMK RGBLight (underglow) state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgblightState {
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub sat: u8,
    pub effects: Vec<LightingEffectInfo>,
}

/// VialRGB (per-key RGB matrix) state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VialRgbState {
    pub version: u16,
    pub maximum_brightness: u8,
    pub mode: u16,
    pub speed: u8,
    pub hue: u8,
    pub sat: u8,
    pub val: u8,
    pub supported_effects: Vec<LightingEffectInfo>,
}

/// Combined lighting snapshot for a keyboard (`None` means not declared in `vial.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingState {
    pub backlight: Option<BacklightState>,
    pub rgblight: Option<RgblightState>,
    pub vialrgb: Option<VialRgbState>,
}

/// Single live lighting update sent from the UI to `VialKeyboard::set_lighting`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LightingUpdate {
    BacklightBrightness { value: u8 },
    BacklightBreathing { enabled: bool },
    RgblightBrightness { value: u8 },
    RgblightEffect { effect: u8 },
    RgblightSpeed { value: u8 },
    RgblightColor { hue: u8, sat: u8, val: u8 },
    VialRgbMode { mode: u16 },
    VialRgbSpeed { value: u8 },
    VialRgbColor { hue: u8, sat: u8, val: u8 },
}

const QMK_RGBLIGHT_EFFECT_DEFS: &[(u16, &str, bool)] = &[
    (0, "All Off", false),
    (1, "Solid Color", true),
    (2, "Breathing 1", true),
    (3, "Breathing 2", true),
    (4, "Breathing 3", true),
    (5, "Breathing 4", true),
    (6, "Rainbow Mood 1", false),
    (7, "Rainbow Mood 2", false),
    (8, "Rainbow Mood 3", false),
    (9, "Rainbow Swirl 1", false),
    (10, "Rainbow Swirl 2", false),
    (11, "Rainbow Swirl 3", false),
    (12, "Rainbow Swirl 4", false),
    (13, "Rainbow Swirl 5", false),
    (14, "Rainbow Swirl 6", false),
    (15, "Snake 1", true),
    (16, "Snake 2", true),
    (17, "Snake 3", true),
    (18, "Snake 4", true),
    (19, "Snake 5", true),
    (20, "Snake 6", true),
    (21, "Knight 1", true),
    (22, "Knight 2", true),
    (23, "Knight 3", true),
    (24, "Christmas", true),
    (25, "Gradient 1", true),
    (26, "Gradient 2", true),
    (27, "Gradient 3", true),
    (28, "Gradient 4", true),
    (29, "Gradient 5", true),
    (30, "Gradient 6", true),
    (31, "Gradient 7", true),
    (32, "Gradient 8", true),
    (33, "Gradient 9", true),
    (34, "Gradient 10", true),
    (35, "RGB Test", true),
    (36, "Alternating", true),
];

const VIALRGB_EFFECT_DEFS: &[(u16, &str)] = &[
    (0, "Disable"),
    (1, "Direct Control"),
    (2, "Solid Color"),
    (3, "Alphas Mods"),
    (4, "Gradient Up Down"),
    (5, "Gradient Left Right"),
    (6, "Breathing"),
    (7, "Band Sat"),
    (8, "Band Val"),
    (9, "Band Pinwheel Sat"),
    (10, "Band Pinwheel Val"),
    (11, "Band Spiral Sat"),
    (12, "Band Spiral Val"),
    (13, "Cycle All"),
    (14, "Cycle Left Right"),
    (15, "Cycle Up Down"),
    (16, "Rainbow Moving Chevron"),
    (17, "Cycle Out In"),
    (18, "Cycle Out In Dual"),
    (19, "Cycle Pinwheel"),
    (20, "Cycle Spiral"),
    (21, "Dual Beacon"),
    (22, "Rainbow Beacon"),
    (23, "Rainbow Pinwheels"),
    (24, "Raindrops"),
    (25, "Jellybean Raindrops"),
    (26, "Hue Breathing"),
    (27, "Hue Pendulum"),
    (28, "Hue Wave"),
    (29, "Typing Heatmap"),
    (30, "Digital Rain"),
    (31, "Solid Reactive Simple"),
    (32, "Solid Reactive"),
    (33, "Solid Reactive Wide"),
    (34, "Solid Reactive Multiwide"),
    (35, "Solid Reactive Cross"),
    (36, "Solid Reactive Multicross"),
    (37, "Solid Reactive Nexus"),
    (38, "Solid Reactive Multinexus"),
    (39, "Splash"),
    (40, "Multisplash"),
    (41, "Solid Splash"),
    (42, "Solid Multisplash"),
    (43, "Pixel Rain"),
    (44, "Pixel Fractal"),
];

pub fn qmk_rgblight_effects() -> Vec<LightingEffectInfo> {
    QMK_RGBLIGHT_EFFECT_DEFS
        .iter()
        .map(|&(id, name, uses_color)| LightingEffectInfo {
            id,
            name: name.to_string(),
            uses_color,
        })
        .collect()
}

pub fn vialrgb_effects_from_ids(ids: &[u16]) -> Vec<LightingEffectInfo> {
    let mut out = Vec::with_capacity(ids.len());
    for &id in ids {
        let name = VIALRGB_EFFECT_DEFS
            .iter()
            .find(|&&(def_id, _)| def_id == id)
            .map(|&(_, n)| n.to_string())
            .unwrap_or_else(|| format!("Effect {id}"));
        let uses_color = !matches!(id, 0 | 13..=25 | 29 | 30);
        out.push(LightingEffectInfo {
            id,
            name,
            uses_color,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_tables_filter_properly() {
        assert_eq!(qmk_rgblight_effects().len(), 37);
        let filtered = vialrgb_effects_from_ids(&[0, 2, 13, 999]);
        assert_eq!(filtered.len(), 4);
        assert_eq!(filtered[1].name, "Solid Color");
        assert!(filtered[1].uses_color);
        assert!(!filtered[0].uses_color);
        assert!(!filtered[2].uses_color);
        assert_eq!(filtered[3].name, "Effect 999");
    }
}
