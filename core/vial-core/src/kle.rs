use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::VialError;

/// One physical key or rotary encoder slot parsed from Vial's KLE layout array.
///
/// All positions and sizes are measured in standard keyboard units (`1u`),
/// making it straightforward for WinUI 3 or AppKit to scale to any DPI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyGeometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub x2: f64,
    pub y2: f64,
    pub width2: f64,
    pub height2: f64,
    pub rotation_angle: f64,
    pub rotation_x: f64,
    pub rotation_y: f64,
    pub row: Option<u8>,
    pub col: Option<u8>,
    pub encoder_index: Option<u8>,
    pub encoder_dir: Option<u8>,
    pub layout_option: Option<(u8, u8)>,
    pub is_decal: bool,
}

#[derive(Debug, Clone)]
struct CursorState {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    x2: f64,
    y2: f64,
    width2: f64,
    height2: f64,
    rotation_angle: f64,
    rotation_x: f64,
    rotation_y: f64,
    decal: bool,
}

impl Default for CursorState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
            x2: 0.0,
            y2: 0.0,
            width2: 1.0,
            height2: 1.0,
            rotation_angle: 0.0,
            rotation_x: 0.0,
            rotation_y: 0.0,
            decal: false,
        }
    }
}

/// Maps raw newline-separated KLE label indices into canonical 12-slot positions.
/// Mirrors `Serial.labelMap` from Keyboard Layout Editor (`kle-serial`).
const LABEL_MAP: [[isize; 12]; 8] = [
    // 0 = no centering
    [0, 6, 2, 8, 9, 11, 3, 5, 1, 4, 7, 10],
    // 1 = center x
    [1, 7, -1, -1, 9, 11, 4, -1, -1, -1, -1, 10],
    // 2 = center y
    [3, -1, 5, -1, 9, 11, -1, -1, 4, -1, -1, 10],
    // 3 = center x & y
    [4, -1, -1, -1, 9, 11, -1, -1, -1, -1, -1, 10],
    // 4 = center front (default)
    [0, 6, 2, 8, 10, -1, 3, 5, 1, 4, 7, -1],
    // 5 = center front & x
    [1, 7, -1, -1, 10, -1, 4, -1, -1, -1, -1, -1],
    // 6 = center front & y
    [3, -1, 5, -1, 10, -1, -1, -1, 4, -1, -1, -1],
    // 7 = center front & x & y
    [4, -1, -1, -1, 10, -1, -1, -1, -1, -1, -1, -1],
];

fn reorder_labels(raw: &str, align: usize) -> [Option<String>; 12] {
    let mut out: [Option<String>; 12] = Default::default();
    let map = &LABEL_MAP[align.min(7)];
    for (idx, part) in raw.split('\n').enumerate() {
        if idx >= 12 {
            break;
        }
        let target = map[idx];
        if target >= 0 && !part.is_empty() {
            out[target as usize] = Some(part.to_string());
        }
    }
    out
}

fn parse_pair_u8(text: &str, context: &str) -> Result<(u8, u8), VialError> {
    let mut parts = text.split(',');
    let first = parts
        .next()
        .ok_or_else(|| {
            VialError::InvalidLayout(format!("Missing first number in {context}: {text}"))
        })?
        .trim()
        .parse::<u8>()
        .map_err(|_| VialError::InvalidLayout(format!("Invalid number in {context}: {text}")))?;
    let second = parts
        .next()
        .ok_or_else(|| {
            VialError::InvalidLayout(format!("Missing second number in {context}: {text}"))
        })?
        .trim()
        .parse::<u8>()
        .map_err(|_| VialError::InvalidLayout(format!("Invalid number in {context}: {text}")))?;
    Ok((first, second))
}

fn get_f64(map: &serde_json::Map<String, Value>, key: &str) -> Option<f64> {
    map.get(key).and_then(Value::as_f64)
}

/// Parses Vial's `layouts.keymap` JSON array into flat physical key & encoder geometries.
pub fn parse_kle_keymap(rows: &[Value]) -> Result<Vec<KeyGeometry>, VialError> {
    let mut current = CursorState::default();
    let mut cluster_x = 0.0;
    let mut cluster_y = 0.0;
    let mut align: usize = 4; // KLE default alignment
    let mut result = Vec::new();

    for (row_idx, row_val) in rows.iter().enumerate() {
        // The first item in a KLE array can be a metadata object like {"name": "..."}.
        if let Value::Object(_) = row_val {
            if row_idx == 0 {
                continue;
            }
            return Err(VialError::InvalidLayout(format!(
                "Unexpected metadata object at row index {row_idx}"
            )));
        }

        let Some(items) = row_val.as_array() else {
            return Err(VialError::InvalidLayout(format!(
                "Expected array at row index {row_idx}"
            )));
        };

        let mut seen_key_in_row = false;
        const MAX_KLE_KEYS: usize = 2048;

        for (item_idx, item) in items.iter().enumerate() {
            match item {
                Value::Object(props) => {
                    if seen_key_in_row
                        && (props.contains_key("r")
                            || props.contains_key("rx")
                            || props.contains_key("ry"))
                    {
                        return Err(VialError::InvalidLayout(
                            "Rotation properties (r, rx, ry) may only appear before the first key of a row".to_string(),
                        ));
                    }

                    if let Some(r) = get_f64(props, "r") {
                        current.rotation_angle = r;
                    }
                    if let Some(rx) = get_f64(props, "rx") {
                        current.rotation_x = rx;
                        cluster_x = rx;
                        current.x = cluster_x;
                        current.y = cluster_y;
                    }
                    if let Some(ry) = get_f64(props, "ry") {
                        current.rotation_y = ry;
                        cluster_y = ry;
                        current.x = cluster_x;
                        current.y = cluster_y;
                    }
                    if let Some(a) = props.get("a").and_then(Value::as_u64) {
                        align = (a as usize).min(7);
                    }
                    if let Some(dx) = get_f64(props, "x") {
                        current.x += dx;
                    }
                    if let Some(dy) = get_f64(props, "y") {
                        current.y += dy;
                    }
                    if let Some(w) = get_f64(props, "w") {
                        current.width = w;
                        current.width2 = w;
                    }
                    if let Some(h) = get_f64(props, "h") {
                        current.height = h;
                        current.height2 = h;
                    }
                    if let Some(x2) = get_f64(props, "x2") {
                        current.x2 = x2;
                    }
                    if let Some(y2) = get_f64(props, "y2") {
                        current.y2 = y2;
                    }
                    if let Some(w2) = get_f64(props, "w2") {
                        current.width2 = w2;
                    }
                    if let Some(h2) = get_f64(props, "h2") {
                        current.height2 = h2;
                    }
                    if let Some(d) = props.get("d").and_then(Value::as_bool) {
                        current.decal = d;
                    }
                }
                Value::String(label_text) => {
                    seen_key_in_row = true;
                    if result.len() >= MAX_KLE_KEYS {
                        return Err(VialError::InvalidLayout(format!(
                            "Layout exceeds safety cap of {MAX_KLE_KEYS} keys"
                        )));
                    }

                    let labels = reorder_labels(label_text, align);
                    let width2 = if current.width2 == 0.0 {
                        current.width
                    } else {
                        current.width2
                    };
                    let height2 = if current.height2 == 0.0 {
                        current.height
                    } else {
                        current.height2
                    };

                    if !current.x.is_finite()
                        || !current.y.is_finite()
                        || !current.width.is_finite()
                        || !current.height.is_finite()
                        || !current.x2.is_finite()
                        || !current.y2.is_finite()
                        || !width2.is_finite()
                        || !height2.is_finite()
                        || !current.rotation_angle.is_finite()
                        || !current.rotation_x.is_finite()
                        || !current.rotation_y.is_finite()
                    {
                        return Err(VialError::InvalidLayout(
                            "Layout contains non-finite numeric coordinates".to_string(),
                        ));
                    }
                    if current.width <= 0.0
                        || current.height <= 0.0
                        || width2 <= 0.0
                        || height2 <= 0.0
                    {
                        return Err(VialError::InvalidLayout(
                            "Key width and height must be positive".to_string(),
                        ));
                    }

                    let mut row = None;
                    let mut col = None;
                    let mut encoder_index = None;
                    let mut encoder_dir = None;

                    // Vial marks rotary encoder slots with "e" in label slot 4.
                    if labels[4].as_deref() == Some("e") {
                        if let Some(ref pair) = labels[0] {
                            let (idx, dir) = parse_pair_u8(pair, "encoder label")?;
                            if dir > 1 {
                                return Err(VialError::InvalidLayout(format!(
                                    "Encoder direction must be 0 or 1, got {dir}"
                                )));
                            }
                            encoder_index = Some(idx);
                            encoder_dir = Some(dir);
                        }
                    } else if current.decal {
                        // Decorative decals may contain freeform text with commas (e.g. "Rev 1, 2024").
                        if let Some(ref pair) = labels[0] {
                            if let Ok((r, c)) = parse_pair_u8(pair, "decal matrix label") {
                                row = Some(r);
                                col = Some(c);
                            }
                        }
                    } else if let Some(ref pair) = labels[0] {
                        if pair.contains(',') {
                            let (r, c) = parse_pair_u8(pair, "key matrix label")?;
                            row = Some(r);
                            col = Some(c);
                        }
                    }

                    // Bottom-right corner (label slot 8) encodes "layout_index,option_index".
                    let layout_option = if current.decal {
                        labels[8].as_deref().and_then(|opt_text| {
                            parse_pair_u8(opt_text, "decal layout option").ok()
                        })
                    } else {
                        match labels[8] {
                            Some(ref opt_text) => {
                                Some(parse_pair_u8(opt_text, "layout option label")?)
                            }
                            None => None,
                        }
                    };

                    result.push(KeyGeometry {
                        x: current.x,
                        y: current.y,
                        width: current.width,
                        height: current.height,
                        x2: current.x2,
                        y2: current.y2,
                        width2,
                        height2,
                        rotation_angle: current.rotation_angle,
                        rotation_x: current.rotation_x,
                        rotation_y: current.rotation_y,
                        row,
                        col,
                        encoder_index,
                        encoder_dir,
                        layout_option,
                        is_decal: current.decal,
                    });

                    // Advance cursor and reset per-key overrides.
                    current.x += current.width;
                    current.width = 1.0;
                    current.height = 1.0;
                    current.x2 = 0.0;
                    current.y2 = 0.0;
                    current.width2 = 0.0;
                    current.height2 = 0.0;
                    current.decal = false;
                }
                _ => {
                    return Err(VialError::InvalidLayout(format!(
                        "Unexpected item type in row {row_idx}, item {item_idx}"
                    )));
                }
            }
        }

        current.y += 1.0;
        current.x = current.rotation_x;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_grid_sized_rotated_encoder_option_and_decal() {
        let layout = json!([
            { "name": "Test Board" },
            [
                "0,0",
                { "x": 0.25, "w": 1.5 },
                "0,1\n\n\n0,1",
                { "d": true },
                "Logo"
            ],
            [
                { "r": 15, "rx": 1, "ry": 2, "y": 0.5 },
                "1,0",
                "0,0\n\n\n\n\n\n\n\n\ne"
            ]
        ]);

        let keys = parse_kle_keymap(layout.as_array().expect("array")).expect("valid KLE");
        assert_eq!(keys.len(), 5);

        // First key: standard 1u at (0,0)
        assert_eq!((keys[0].row, keys[0].col), (Some(0), Some(0)));
        assert_eq!((keys[0].x, keys[0].y, keys[0].width), (0.0, 0.0, 1.0));

        // Second key: offset +0.25, width 1.5, layout option (0, 1)
        assert_eq!((keys[1].row, keys[1].col), (Some(0), Some(1)));
        assert_eq!((keys[1].x, keys[1].width), (1.25, 1.5));
        assert_eq!(keys[1].layout_option, Some((0, 1)));

        // Third key: decal
        assert!(keys[2].is_decal);
        assert_eq!((keys[2].row, keys[2].col), (None, None));

        // Fourth key: rotated cluster at rx=1, ry=2, y offset 0.5
        assert_eq!(keys[3].rotation_angle, 15.0);
        assert_eq!((keys[3].rotation_x, keys[3].rotation_y), (1.0, 2.0));
        assert_eq!((keys[3].x, keys[3].y), (1.0, 2.5));
        assert_eq!((keys[3].row, keys[3].col), (Some(1), Some(0)));

        // Fifth key: rotary encoder 0, dir 0 (center label "e" at slot 4 with default align=4 -> raw index 9)
        assert_eq!(
            (keys[4].encoder_index, keys[4].encoder_dir),
            (Some(0), Some(0))
        );
    }

    #[test]
    fn parses_vial_encoder_center_label_slot() {
        // Default align=4 maps raw newline index 4 -> slot 10, raw index 9 -> slot 4 ("e").
        let layout = json!([["0,0\n\n\n\n\n\n\n\n\ne", "0,1\n\n\n\n\n\n\n\n\ne"]]);
        let keys = parse_kle_keymap(layout.as_array().expect("array")).expect("valid encoder KLE");
        assert_eq!(keys.len(), 2);
        assert_eq!(
            (keys[0].encoder_index, keys[0].encoder_dir),
            (Some(0), Some(0))
        );
        assert_eq!(
            (keys[1].encoder_index, keys[1].encoder_dir),
            (Some(0), Some(1))
        );
    }

    #[test]
    fn allows_comma_decals_and_multiple_leading_property_objects() {
        let layout = json!([
            [
                { "c": "#cccccc" },
                { "r": 10, "rx": 1, "ry": 1 },
                "0,0",
                { "d": true },
                "Rev 1, 2024\n\n\nNote, Here"
            ]
        ]);
        let keys = parse_kle_keymap(layout.as_array().expect("array")).expect("valid KLE");
        assert_eq!(keys.len(), 2);
        assert_eq!((keys[0].row, keys[0].col), (Some(0), Some(0)));
        assert!(keys[1].is_decal);
        assert_eq!((keys[1].row, keys[1].col), (None, None));
        assert_eq!(keys[1].layout_option, None);
    }
}
