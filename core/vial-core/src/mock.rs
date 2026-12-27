use std::collections::BTreeMap;
use std::io::Cursor;

use serde_json::json;

use crate::dynamic::{
    AltRepeatKeyEntry, ComboEntry, KeyOverrideEntry, TapDanceEntry, AREP_OPT_ENABLED,
    KO_OPT_ENABLED,
};
use crate::error::VialError;
use crate::keycodes::decode_keycode_for_protocol;
use crate::macros::{serialize_macros, MacroAction};
use crate::protocol::{
    CMD_VIAL_DYNAMIC_ENTRY_OP, CMD_VIAL_GET_DEFINITION, CMD_VIAL_GET_ENCODER,
    CMD_VIAL_GET_KEYBOARD_ID, CMD_VIAL_GET_SIZE, CMD_VIAL_GET_UNLOCK_STATUS, CMD_VIAL_LOCK,
    CMD_VIAL_QMK_SETTINGS_GET, CMD_VIAL_QMK_SETTINGS_QUERY, CMD_VIAL_QMK_SETTINGS_RESET,
    CMD_VIAL_QMK_SETTINGS_SET, CMD_VIAL_SET_ENCODER, CMD_VIAL_UNLOCK_POLL, CMD_VIAL_UNLOCK_START,
    CMD_VIA_GET_KEYBOARD_VALUE, CMD_VIA_GET_LAYER_COUNT, CMD_VIA_GET_PROTOCOL_VERSION,
    CMD_VIA_KEYMAP_GET_BUFFER, CMD_VIA_LIGHTING_GET_VALUE, CMD_VIA_LIGHTING_SAVE,
    CMD_VIA_LIGHTING_SET_VALUE, CMD_VIA_MACRO_GET_BUFFER, CMD_VIA_MACRO_GET_BUFFER_SIZE,
    CMD_VIA_MACRO_GET_COUNT, CMD_VIA_MACRO_SET_BUFFER, CMD_VIA_SET_KEYBOARD_VALUE,
    CMD_VIA_SET_KEYCODE, CMD_VIA_VIAL_PREFIX, DYNAMIC_VIAL_ALT_REPEAT_KEY_GET,
    DYNAMIC_VIAL_ALT_REPEAT_KEY_SET, DYNAMIC_VIAL_COMBO_GET, DYNAMIC_VIAL_COMBO_SET,
    DYNAMIC_VIAL_GET_NUMBER_OF_ENTRIES, DYNAMIC_VIAL_KEY_OVERRIDE_GET,
    DYNAMIC_VIAL_KEY_OVERRIDE_SET, DYNAMIC_VIAL_TAP_DANCE_GET, DYNAMIC_VIAL_TAP_DANCE_SET, MSG_LEN,
    VIALRGB_GET_INFO, VIALRGB_GET_MODE, VIALRGB_GET_SUPPORTED, VIALRGB_SET_MODE,
    VIA_LAYOUT_OPTIONS, VIA_SWITCH_MATRIX_STATE,
};
use crate::transport::HidTransport;

/// Default number of unlock poll ticks before the virtual keyboard unlocks.
const MOCK_UNLOCK_POLL_TICKS: u8 = 12;

fn default_mock_qmk_settings() -> BTreeMap<u16, u32> {
    BTreeMap::from([
        (1, 0),    // Grave Escape flags
        (2, 50),   // Combo term (ms)
        (3, 0),    // Auto Shift flags
        (4, 175),  // Auto Shift timeout (ms)
        (5, 5),    // One Shot tap toggle
        (6, 5000), // One Shot timeout (ms)
        (7, 200),  // Tapping Term (ms)
        (8, 0),    // Tap-Hold flags
        (9, 10),   // Mousekey delay
        (10, 20),  // Mousekey interval
        (11, 8),   // Mousekey move delta
        (12, 8),   // Mousekey max speed
        (13, 40),  // Mousekey time to max
        (14, 10),  // Mousekey wheel delay
        (15, 80),  // Mousekey wheel interval
        (16, 8),   // Mousekey wheel max speed
        (17, 40),  // Mousekey wheel time to max
        (18, 0),   // Tap code delay
        (19, 80),  // Tap hold caps delay
        (20, 5),   // Tapping toggle
        (21, 128), // Magic flags (NKRO bit 7 enabled)
    ])
}

/// Built-in virtual Vial keyboard for safe offline testing.
///
/// Serves a real XZ-compressed Vial JSON definition (matching `vial-qmk` firmware)
/// over the exact same 32-byte raw HID packet format as a physical keyboard.
pub struct MockVialKeyboard {
    via_protocol: u16,
    vial_protocol: u32,
    keyboard_uid: u64,
    rows: usize,
    cols: usize,
    layers: usize,
    compressed_definition: Vec<u8>,
    /// Keymap laid out as `[layer][row][col]` of 16-bit QMK keycodes.
    keymap: Vec<Vec<Vec<u16>>>,
    /// Encoder bindings laid out as `[layer]` -> `(counter_clockwise, clockwise)`.
    encoders: Vec<(u16, u16)>,
    layout_options: u32,
    unlocked: bool,
    unlock_in_progress: bool,
    unlock_counter: u8,
    unlock_keys: Vec<(u8, u8)>,
    /// Simulated pressed keys for the Matrix Tester (`[row][col]`).
    pressed_matrix: Vec<Vec<bool>>,
    /// Number of dynamic macro slots exposed by the virtual keyboard.
    macro_count: u8,
    /// Total virtual EEPROM bytes reserved for macros.
    macro_memory: u16,
    /// Raw NUL-separated macro buffer matching Vial firmware storage.
    macro_buffer: Vec<u8>,
    tap_dance: Vec<[u8; 10]>,
    combos: Vec<[u8; 10]>,
    key_overrides: Vec<[u8; 10]>,
    alt_repeat_keys: Vec<[u8; 6]>,
    rgb_mode: u16,
    rgb_speed: u8,
    rgb_hue: u8,
    rgb_sat: u8,
    rgb_val: u8,
    rgb_max_brightness: u8,
    rgb_supported_effects: Vec<u16>,
    qmk_settings: BTreeMap<u16, u32>,
}

impl Default for MockVialKeyboard {
    fn default() -> Self {
        Self::new()
    }
}

impl MockVialKeyboard {
    pub fn new() -> Self {
        let definition = json!({
            "name": "Vial-NewUI Virtual 4x5",
            "vendorId": "0xFEED",
            "productId": "0x0001",
            "lighting": "vialrgb",
            "matrix": { "rows": 4, "cols": 5 },
            "layouts": {
                "labels": ["Split Bottom Right"],
                "keymap": [
                    [
                        "0,0", "0,1", "0,2", "0,3",
                        "0,0\n\n\n\n\n\n\n\n\ne"
                    ],
                    [
                        "1,0", "1,1", "1,2", "1,3",
                        "0,1\n\n\n\n\n\n\n\n\ne"
                    ],
                    [
                        "2,0", "2,1", "2,2", "2,3", "2,4"
                    ],
                    [
                        "3,0",
                        { "w": 2 },
                        "3,1",
                        "3,2\n\n\n0,0",
                        "3,3\n\n\n0,1",
                        "3,4\n\n\n0,1"
                    ]
                ]
            }
        });

        let raw_json = serde_json::to_vec(&definition).expect("valid mock JSON");
        let mut compressed_definition = Vec::new();
        lzma_rs::xz_compress(&mut Cursor::new(&raw_json), &mut compressed_definition)
            .expect("XZ compression of mock definition should succeed");

        // Layer 0: realistic compact layout with basic keys + MO(1)
        let layer0 = vec![
            vec![0x0029, 0x001E, 0x001F, 0x0020, 0x0021], // Esc, 1, 2, 3, 4
            vec![0x0014, 0x001A, 0x0008, 0x0015, 0x0017], // Q, W, E, R, T
            vec![0x0004, 0x0016, 0x0007, 0x0009, 0x000A], // A, S, D, F, G
            vec![0x00E0, 0x002C, 0x5221, 0x0028, 0x002A], // LCtrl, Space, MO(1), Enter, Bksp
        ];

        // Layer 1: function & arrow keys
        let layer1 = vec![
            vec![0x003A, 0x003B, 0x003C, 0x003D, 0x003E], // F1..F5
            vec![0x0001, 0x0052, 0x0001, 0x0001, 0x0001], // TRNS, Up...
            vec![0x0050, 0x0051, 0x004F, 0x0001, 0x0001], // Left, Down, Right...
            vec![0x0001, 0x0001, 0x0001, 0x0001, 0x004C], // ..., Del
        ];

        let rows = 4;
        let cols = 5;
        let macro_count: u8 = 8;
        let macro_memory: u16 = 512;

        // Pre-populate M0 and M1 so the Macros tab shows realistic examples immediately.
        let initial_macros = vec![
            vec![
                MacroAction::Text {
                    text: "Hello from Vial-NewUI!".into(),
                },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x0028, 6)], // KC_ENT
                },
            ],
            vec![
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)], // KC_LCTL
                },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x0006, 6)], // KC_C
                },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)], // KC_LCTL
                },
                MacroAction::Delay { ms: 50 },
                MacroAction::Down {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)], // KC_LCTL
                },
                MacroAction::Tap {
                    keycodes: vec![decode_keycode_for_protocol(0x0019, 6)], // KC_V
                },
                MacroAction::Up {
                    keycodes: vec![decode_keycode_for_protocol(0x00E0, 6)], // KC_LCTL
                },
            ],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
        ];
        let mut macro_buffer = serialize_macros(&initial_macros, usize::from(macro_count), 6)
            .expect("valid mock macros");
        macro_buffer.resize(usize::from(macro_memory), 0);

        let mut tap_dance = vec![TapDanceEntry::empty(6).to_bytes(); 4];
        tap_dance[0] = TapDanceEntry {
            on_tap: decode_keycode_for_protocol(0x002C, 6), // Space
            on_hold: decode_keycode_for_protocol(0x00E1, 6), // LShift
            on_double_tap: decode_keycode_for_protocol(0x0028, 6), // Enter
            on_tap_hold: decode_keycode_for_protocol(0x0000, 6),
            tapping_term: 200,
        }
        .to_bytes();

        let mut combos = vec![ComboEntry::empty(6).to_bytes(); 4];
        combos[0] = ComboEntry {
            key1: decode_keycode_for_protocol(0x0014, 6), // Q
            key2: decode_keycode_for_protocol(0x001A, 6), // W
            key3: decode_keycode_for_protocol(0x0000, 6),
            key4: decode_keycode_for_protocol(0x0000, 6),
            output: decode_keycode_for_protocol(0x0029, 6), // Esc
        }
        .to_bytes();

        let mut key_overrides = vec![KeyOverrideEntry::empty(6).to_bytes(); 4];
        key_overrides[0] = KeyOverrideEntry {
            trigger: decode_keycode_for_protocol(0x002A, 6), // Bksp
            replacement: decode_keycode_for_protocol(0x004C, 6), // Del
            layers: 0xFFFF,
            trigger_mods: 0x02, // Shift
            negative_mod_mask: 0,
            suppressed_mods: 0x02,
            options: KO_OPT_ENABLED,
        }
        .to_bytes();

        let mut alt_repeat_keys = vec![AltRepeatKeyEntry::empty(6).to_bytes(); 4];
        alt_repeat_keys[0] = AltRepeatKeyEntry {
            keycode: decode_keycode_for_protocol(0x0004, 6), // A
            alt_keycode: decode_keycode_for_protocol(0x0005, 6), // B
            allowed_mods: 0,
            options: AREP_OPT_ENABLED,
        }
        .to_bytes();

        Self {
            via_protocol: 9,
            vial_protocol: 6,
            keyboard_uid: 0x0001_0203_0405_0607,
            rows,
            cols,
            layers: 2,
            compressed_definition,
            keymap: vec![layer0, layer1],
            encoders: vec![
                (0x00AA, 0x00A9), // Layer 0: CCW Vol-, CW Vol+
                (0x00AC, 0x00AB), // Layer 1: CCW Prev, CW Next
            ],
            layout_options: 0,
            unlocked: false,
            unlock_in_progress: false,
            unlock_counter: 0,
            unlock_keys: vec![(0, 0), (0, 1)],
            pressed_matrix: vec![vec![false; cols]; rows],
            macro_count,
            macro_memory,
            macro_buffer,
            tap_dance,
            combos,
            key_overrides,
            alt_repeat_keys,
            rgb_mode: 2, // Solid Color
            rgb_speed: 128,
            rgb_hue: 150,
            rgb_sat: 220,
            rgb_val: 180,
            rgb_max_brightness: 200,
            rgb_supported_effects: vec![0, 2, 4, 5, 6, 13, 14, 16, 20, 29, 30, 39],
            qmk_settings: default_mock_qmk_settings(),
        }
    }

    /// Creates a safe virtual VIA keyboard sized to match a sideloaded VIA `.json` file.
    pub fn for_sideload_definition(definition: &serde_json::Value) -> Result<Self, VialError> {
        let rows = definition
            .get("matrix")
            .and_then(|m| m.get("rows"))
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| VialError::InvalidLayout("Missing matrix.rows in VIA JSON".into()))?
            as usize;
        let cols = definition
            .get("matrix")
            .and_then(|m| m.get("cols"))
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| VialError::InvalidLayout("Missing matrix.cols in VIA JSON".into()))?
            as usize;
        if rows == 0 || cols == 0 || rows > 64 || cols > 64 {
            return Err(VialError::InvalidLayout(format!(
                "Unsupported matrix size {rows}x{cols} in VIA JSON"
            )));
        }

        let mut mock = Self::new();
        mock.rows = rows;
        mock.cols = cols;
        mock.layers = 2;
        mock.vial_protocol = 0;
        mock.unlocked = true;
        mock.macro_buffer.fill(0);
        mock.pressed_matrix = vec![vec![false; cols]; rows];
        // Fill Layer 0 with sequential A..Z/1..0 keycodes so keys look clear on canvas.
        let mut layer0 = vec![vec![0x0004u16; cols]; rows];
        let mut next_kc: u16 = 0x0004;
        for row in &mut layer0 {
            for cell in row {
                *cell = next_kc;
                next_kc = if next_kc >= 0x0027 {
                    0x0004
                } else {
                    next_kc + 1
                };
            }
        }
        let layer1 = vec![vec![0x0001u16; cols]; rows];
        mock.keymap = vec![layer0, layer1];
        Ok(mock)
    }

    /// Simulates pressing or releasing a physical switch on the virtual keyboard.
    pub fn set_matrix_key(&mut self, row: u8, col: u8, pressed: bool) -> Result<(), VialError> {
        let r = row as usize;
        let c = col as usize;
        if r >= self.rows || c >= self.cols {
            return Err(VialError::Protocol(format!(
                "Mock matrix coordinate ({row}, {col}) is out of bounds ({}x{})",
                self.rows, self.cols
            )));
        }
        self.pressed_matrix[r][c] = pressed;
        Ok(())
    }

    fn flat_keymap_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.layers * self.rows * self.cols * 2);
        for layer in &self.keymap {
            for row in layer {
                for &code in row {
                    out.extend_from_slice(&code.to_be_bytes());
                }
            }
        }
        out
    }
}

impl HidTransport for MockVialKeyboard {
    fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError> {
        let mut resp = [0u8; MSG_LEN];

        match packet[0] {
            CMD_VIA_GET_PROTOCOL_VERSION => {
                resp[0] = CMD_VIA_GET_PROTOCOL_VERSION;
                resp[1..3].copy_from_slice(&self.via_protocol.to_be_bytes());
            }
            CMD_VIA_GET_LAYER_COUNT => {
                resp[0] = CMD_VIA_GET_LAYER_COUNT;
                resp[1] = self.layers as u8;
            }
            CMD_VIA_GET_KEYBOARD_VALUE if packet[1] == VIA_LAYOUT_OPTIONS => {
                resp[0] = CMD_VIA_GET_KEYBOARD_VALUE;
                resp[1] = VIA_LAYOUT_OPTIONS;
                resp[2..6].copy_from_slice(&self.layout_options.to_be_bytes());
            }
            CMD_VIA_GET_KEYBOARD_VALUE if packet[1] == VIA_SWITCH_MATRIX_STATE => {
                resp[0] = CMD_VIA_GET_KEYBOARD_VALUE;
                resp[1] = VIA_SWITCH_MATRIX_STATE;
                // Mirror real Vial security: matrix stays blank while locked.
                if self.unlocked {
                    let row_bytes = self.cols.div_ceil(8);
                    for (r, row) in self.pressed_matrix.iter().enumerate() {
                        let start = 2 + r * row_bytes;
                        if start + row_bytes > MSG_LEN {
                            break;
                        }
                        for (c, &pressed) in row.iter().enumerate() {
                            if pressed {
                                let byte_idx = start + (row_bytes - 1 - (c / 8));
                                resp[byte_idx] |= 1 << (c % 8);
                            }
                        }
                    }
                }
            }
            CMD_VIA_SET_KEYBOARD_VALUE if packet[1] == VIA_LAYOUT_OPTIONS => {
                self.layout_options =
                    u32::from_be_bytes([packet[2], packet[3], packet[4], packet[5]]);
                resp.copy_from_slice(packet);
            }
            CMD_VIA_SET_KEYCODE => {
                let layer = packet[1] as usize;
                let row = packet[2] as usize;
                let col = packet[3] as usize;
                let keycode = u16::from_be_bytes([packet[4], packet[5]]);
                if layer < self.layers && row < self.rows && col < self.cols {
                    self.keymap[layer][row][col] = keycode;
                }
                resp.copy_from_slice(packet);
            }
            CMD_VIA_LIGHTING_GET_VALUE => match packet[1] {
                VIALRGB_GET_INFO => {
                    resp[0] = CMD_VIA_LIGHTING_GET_VALUE;
                    resp[1] = VIALRGB_GET_INFO;
                    resp[2..4].copy_from_slice(&1u16.to_le_bytes()); // VialRGB v1
                    resp[4] = self.rgb_max_brightness;
                }
                VIALRGB_GET_MODE => {
                    resp[0] = CMD_VIA_LIGHTING_GET_VALUE;
                    resp[1] = VIALRGB_GET_MODE;
                    resp[2..4].copy_from_slice(&self.rgb_mode.to_le_bytes());
                    resp[4] = self.rgb_speed;
                    resp[5] = self.rgb_hue;
                    resp[6] = self.rgb_sat;
                    resp[7] = self.rgb_val;
                }
                VIALRGB_GET_SUPPORTED => {
                    resp[0] = CMD_VIA_LIGHTING_GET_VALUE;
                    resp[1] = VIALRGB_GET_SUPPORTED;
                    let after = u16::from_le_bytes([packet[2], packet[3]]);
                    let mut out = 2usize;
                    let mut wrote_any = false;
                    for &id in &self.rgb_supported_effects {
                        if id > after && out + 2 <= MSG_LEN {
                            resp[out..out + 2].copy_from_slice(&id.to_le_bytes());
                            out += 2;
                            wrote_any = true;
                        }
                    }
                    if out + 2 <= MSG_LEN || !wrote_any {
                        resp[out..out + 2].copy_from_slice(&0xFFFFu16.to_le_bytes());
                    }
                }
                _ => {}
            },
            CMD_VIA_LIGHTING_SET_VALUE => {
                if packet[1] == VIALRGB_SET_MODE {
                    self.rgb_mode = u16::from_le_bytes([packet[2], packet[3]]);
                    self.rgb_speed = packet[4];
                    self.rgb_hue = packet[5];
                    self.rgb_sat = packet[6];
                    self.rgb_val = packet[7].min(self.rgb_max_brightness);
                }
                resp.copy_from_slice(packet);
            }
            CMD_VIA_LIGHTING_SAVE => {
                resp[0] = CMD_VIA_LIGHTING_SAVE;
            }
            CMD_VIA_KEYMAP_GET_BUFFER => {
                let offset = u16::from_be_bytes([packet[1], packet[2]]) as usize;
                let size = packet[3] as usize;
                let flat = self.flat_keymap_bytes();
                let end = offset.saturating_add(size).min(flat.len());
                resp[0..4].copy_from_slice(&packet[0..4]);
                if offset < flat.len() && end - offset <= MSG_LEN - 4 {
                    resp[4..4 + (end - offset)].copy_from_slice(&flat[offset..end]);
                }
            }
            CMD_VIA_MACRO_GET_COUNT => {
                resp[0] = CMD_VIA_MACRO_GET_COUNT;
                resp[1] = self.macro_count;
            }
            CMD_VIA_MACRO_GET_BUFFER_SIZE => {
                resp[0] = CMD_VIA_MACRO_GET_BUFFER_SIZE;
                resp[1..3].copy_from_slice(&self.macro_memory.to_be_bytes());
            }
            CMD_VIA_MACRO_GET_BUFFER => {
                let offset = u16::from_be_bytes([packet[1], packet[2]]) as usize;
                let size = (packet[3] as usize).min(MSG_LEN - 4);
                let end = offset.saturating_add(size).min(self.macro_buffer.len());
                resp[0..4].copy_from_slice(&packet[0..4]);
                if offset < self.macro_buffer.len() {
                    let count = end - offset;
                    resp[4..4 + count].copy_from_slice(&self.macro_buffer[offset..end]);
                }
            }
            CMD_VIA_MACRO_SET_BUFFER => {
                let offset = u16::from_be_bytes([packet[1], packet[2]]) as usize;
                let size = (packet[3] as usize).min(MSG_LEN - 4);
                // Mirror real Vial security: ignore macro writes while locked.
                if self.unlocked && offset < self.macro_buffer.len() {
                    let end = offset.saturating_add(size).min(self.macro_buffer.len());
                    let count = end - offset;
                    self.macro_buffer[offset..end].copy_from_slice(&packet[4..4 + count]);
                }
                resp.copy_from_slice(packet);
            }
            CMD_VIA_VIAL_PREFIX => match packet[1] {
                CMD_VIAL_GET_KEYBOARD_ID => {
                    resp[0..4].copy_from_slice(&self.vial_protocol.to_le_bytes());
                    resp[4..12].copy_from_slice(&self.keyboard_uid.to_le_bytes());
                }
                CMD_VIAL_GET_SIZE => {
                    let size = self.compressed_definition.len() as u32;
                    resp[0..4].copy_from_slice(&size.to_le_bytes());
                }
                CMD_VIAL_GET_DEFINITION => {
                    let block =
                        u32::from_le_bytes([packet[2], packet[3], packet[4], packet[5]]) as usize;
                    let start = block.saturating_mul(MSG_LEN);
                    if start < self.compressed_definition.len() {
                        let end = (start + MSG_LEN).min(self.compressed_definition.len());
                        resp[..end - start]
                            .copy_from_slice(&self.compressed_definition[start..end]);
                    }
                }
                CMD_VIAL_GET_ENCODER => {
                    let layer = packet[2] as usize;
                    let idx = packet[3] as usize;
                    if idx == 0 {
                        if let Some(&(ccw, cw)) = self.encoders.get(layer) {
                            resp[0..2].copy_from_slice(&ccw.to_be_bytes());
                            resp[2..4].copy_from_slice(&cw.to_be_bytes());
                        }
                    }
                }
                CMD_VIAL_SET_ENCODER => {
                    let layer = packet[2] as usize;
                    let idx = packet[3] as usize;
                    let dir = packet[4];
                    let keycode = u16::from_be_bytes([packet[5], packet[6]]);
                    if idx == 0 {
                        if let Some(pair) = self.encoders.get_mut(layer) {
                            if dir == 0 {
                                pair.0 = keycode;
                            } else if dir == 1 {
                                pair.1 = keycode;
                            }
                        }
                    }
                }
                CMD_VIAL_GET_UNLOCK_STATUS => {
                    resp.fill(0xFF);
                    resp[0] = u8::from(self.unlocked);
                    resp[1] = u8::from(self.unlock_in_progress);
                    for (slot, &(row, col)) in self.unlock_keys.iter().take(15).enumerate() {
                        resp[2 + slot * 2] = row;
                        resp[3 + slot * 2] = col;
                    }
                }
                CMD_VIAL_UNLOCK_START => {
                    if !self.unlocked {
                        self.unlock_in_progress = true;
                        self.unlock_counter = MOCK_UNLOCK_POLL_TICKS;
                    }
                }
                CMD_VIAL_UNLOCK_POLL => {
                    if self.unlock_in_progress {
                        self.unlock_counter = self.unlock_counter.saturating_sub(1);
                        if self.unlock_counter == 0 {
                            self.unlocked = true;
                            self.unlock_in_progress = false;
                        }
                    }
                    resp[0] = u8::from(self.unlocked);
                    resp[1] = u8::from(self.unlock_in_progress);
                    resp[2] = self.unlock_counter;
                }
                CMD_VIAL_LOCK => {
                    self.unlocked = false;
                    self.unlock_in_progress = false;
                    self.unlock_counter = 0;
                }
                CMD_VIAL_QMK_SETTINGS_QUERY => {
                    let after = u16::from_le_bytes([packet[2], packet[3]]);
                    let mut out = 0usize;
                    let mut wrote_any = false;
                    for &qsid in self.qmk_settings.keys() {
                        if qsid > after && out + 2 <= MSG_LEN {
                            resp[out..out + 2].copy_from_slice(&qsid.to_le_bytes());
                            out += 2;
                            wrote_any = true;
                        }
                    }
                    if out + 2 <= MSG_LEN || !wrote_any {
                        resp[out..out + 2].copy_from_slice(&0xFFFFu16.to_le_bytes());
                    }
                }
                CMD_VIAL_QMK_SETTINGS_GET => {
                    let qsid = u16::from_le_bytes([packet[2], packet[3]]);
                    if let Some(&val) = self.qmk_settings.get(&qsid) {
                        resp[0] = 0;
                        let bytes = val.to_le_bytes();
                        resp[1..5].copy_from_slice(&bytes);
                    } else {
                        resp[0] = 1;
                    }
                }
                CMD_VIAL_QMK_SETTINGS_SET => {
                    let qsid = u16::from_le_bytes([packet[2], packet[3]]);
                    if let Some(slot) = self.qmk_settings.get_mut(&qsid) {
                        let val = u32::from_le_bytes([packet[4], packet[5], packet[6], packet[7]]);
                        *slot = val;
                        resp[0] = 0;
                    } else {
                        resp[0] = 1;
                    }
                }
                CMD_VIAL_QMK_SETTINGS_RESET => {
                    self.qmk_settings = default_mock_qmk_settings();
                    resp[0] = 0;
                }
                CMD_VIAL_DYNAMIC_ENTRY_OP => {
                    let sub = packet[2];
                    let idx = packet[3] as usize;
                    match sub {
                        DYNAMIC_VIAL_GET_NUMBER_OF_ENTRIES => {
                            resp[0] = self.tap_dance.len() as u8;
                            resp[1] = self.combos.len() as u8;
                            resp[2] = self.key_overrides.len() as u8;
                            resp[3] = self.alt_repeat_keys.len() as u8;
                            resp[MSG_LEN - 1] = 0b11; // caps_word + layer_lock
                        }
                        DYNAMIC_VIAL_TAP_DANCE_GET => {
                            if let Some(bytes) = self.tap_dance.get(idx) {
                                resp[0] = 0;
                                resp[1..11].copy_from_slice(bytes);
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_TAP_DANCE_SET => {
                            if let Some(bytes) = self.tap_dance.get_mut(idx) {
                                bytes.copy_from_slice(&packet[4..14]);
                                resp[0] = 0;
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_COMBO_GET => {
                            if let Some(bytes) = self.combos.get(idx) {
                                resp[0] = 0;
                                resp[1..11].copy_from_slice(bytes);
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_COMBO_SET => {
                            if let Some(bytes) = self.combos.get_mut(idx) {
                                bytes.copy_from_slice(&packet[4..14]);
                                resp[0] = 0;
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_KEY_OVERRIDE_GET => {
                            if let Some(bytes) = self.key_overrides.get(idx) {
                                resp[0] = 0;
                                resp[1..11].copy_from_slice(bytes);
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_KEY_OVERRIDE_SET => {
                            if let Some(bytes) = self.key_overrides.get_mut(idx) {
                                bytes.copy_from_slice(&packet[4..14]);
                                resp[0] = 0;
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_ALT_REPEAT_KEY_GET => {
                            if let Some(bytes) = self.alt_repeat_keys.get(idx) {
                                resp[0] = 0;
                                resp[1..7].copy_from_slice(bytes);
                            } else {
                                resp[0] = 1;
                            }
                        }
                        DYNAMIC_VIAL_ALT_REPEAT_KEY_SET => {
                            if let Some(bytes) = self.alt_repeat_keys.get_mut(idx) {
                                bytes.copy_from_slice(&packet[4..10]);
                                resp[0] = 0;
                            } else {
                                resp[0] = 1;
                            }
                        }
                        other => {
                            return Err(VialError::Protocol(format!(
                                "Mock keyboard received unsupported dynamic sub-command 0x{other:02X}"
                            )));
                        }
                    }
                }
                other => {
                    return Err(VialError::Protocol(format!(
                        "Mock keyboard received unsupported Vial sub-command 0x{other:02X}"
                    )));
                }
            },
            other => {
                return Err(VialError::Protocol(format!(
                    "Mock keyboard received unsupported VIA command 0x{other:02X}"
                )));
            }
        }

        Ok(resp)
    }
}
