use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dynamic::{
    is_bootloader_keycode, AltRepeatKeyEntry, ComboEntry, KeyOverrideEntry, TapDanceEntry,
};
use crate::error::VialError;
use crate::keycodes::{decode_keycode_for_protocol, KeycodeLabel};
use crate::kle::KeyGeometry;
use crate::lighting::LightingState;
use crate::macros::MacroAction;
use crate::protocol::{
    build_via_set_keycode, build_via_set_layout_options, build_vial_set_encoder, check_via_reply,
    CMD_VIA_SET_KEYBOARD_VALUE, CMD_VIA_SET_KEYCODE, MAX_DECOMPRESSED_DEFINITION_BYTES,
    VIAL_PROTOCOL_ADVANCED_MACROS, VIAL_PROTOCOL_KEYCODES_V6,
};
use crate::transport::HidTransport;

mod features;
mod inspect;
#[cfg(test)]
mod tests;

pub use inspect::{inspect_keyboard, inspect_keyboard_with_sideload};

/// Optional physical layout choice defined in `vial.json` (for example ANSI vs. ISO Enter).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LayoutOption {
    pub index: usize,
    pub name: String,
    pub choices: Vec<String>,
}

/// One rotary encoder's bindings on a specific layer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EncoderBinding {
    pub encoder_index: u8,
    pub clockwise: KeycodeLabel,
    pub counter_clockwise: KeycodeLabel,
}

/// Complete read-only snapshot of a connected (or virtual) Vial keyboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardSnapshot {
    pub name: String,
    pub via_protocol: u16,
    pub vial_protocol: u32,
    /// Hex-encoded 64-bit Vial keyboard UID (safe for JSON/JavaScript consumers).
    pub keyboard_uid: String,
    pub rows: u8,
    pub cols: u8,
    pub layers: u8,
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub unlock_keys: Vec<(u8, u8)>,
    pub definition_bytes: usize,
    pub layout_options_value: Option<u32>,
    #[serde(default)]
    pub layout_option_values: Vec<u32>,
    pub layout_options: Vec<LayoutOption>,
    pub keys: Vec<KeyGeometry>,
    /// Keymap indexed as `keymap[layer][row][col]`.
    pub keymap: Vec<Vec<Vec<KeycodeLabel>>>,
    /// Encoder bindings indexed as `encoders[layer][encoder_index]`.
    pub encoders: Vec<Vec<EncoderBinding>>,
    /// Number of dynamic macro slots reported by firmware (`0` if unsupported).
    pub macro_count: u8,
    /// Total EEPROM bytes reserved for macros (`0` if unsupported).
    pub macro_memory: u16,
    /// Total bytes currently used by all macros including NUL separators.
    pub macro_used_bytes: usize,
    /// Decoded macros indexed as `macros[slot_index]`.
    pub macros: Vec<Vec<MacroAction>>,
    /// Dynamic entry slot counts reported by firmware (Tap Dance, Combos, Key Overrides, Alt Repeat Key).
    #[serde(default)]
    pub tap_dance_count: u8,
    #[serde(default)]
    pub combo_count: u8,
    #[serde(default)]
    pub key_override_count: u8,
    #[serde(default)]
    pub alt_repeat_key_count: u8,
    #[serde(default)]
    pub tap_dance: Vec<TapDanceEntry>,
    #[serde(default)]
    pub combos: Vec<ComboEntry>,
    #[serde(default)]
    pub key_overrides: Vec<KeyOverrideEntry>,
    #[serde(default)]
    pub alt_repeat_keys: Vec<AltRepeatKeyEntry>,
    #[serde(default)]
    pub lighting: LightingState,
    #[serde(default)]
    pub supported_qmk_settings: Vec<u16>,
    #[serde(default)]
    pub qmk_settings: BTreeMap<u16, u32>,
    /// True when the layout was loaded from a local VIA `.json` file instead of keyboard flash.
    #[serde(default)]
    pub is_sideloaded: bool,
    /// Protocol version used to decode/parse keycodes (handles modern VIA v11/v12 sideloading).
    #[serde(default)]
    pub effective_keycode_protocol: u32,
    /// Protocol version used to encode/decode macro bytecode (handles VIA v11/v12 sideloading).
    #[serde(default)]
    pub effective_macro_protocol: u32,
    /// True when macro bytecode supports millisecond delays.
    #[serde(default)]
    pub macro_supports_delays: bool,
    /// True when macro bytecode supports 16-bit extended Vial keycodes.
    #[serde(default)]
    pub macro_supports_ext_keycodes: bool,
    /// True when Rust-side Read-Only Safety is active for this session.
    #[serde(default)]
    pub read_only: bool,
}

/// Returns the keycode protocol version to use for a keyboard (Vial v5/v6 or VIA v11+/legacy).
pub fn effective_keycode_protocol(
    is_sideloaded: bool,
    via_protocol: u16,
    vial_protocol: u32,
) -> u32 {
    if is_sideloaded {
        if via_protocol >= 11 {
            VIAL_PROTOCOL_KEYCODES_V6
        } else {
            5
        }
    } else {
        vial_protocol
    }
}

/// Returns the macro bytecode protocol version to use for a keyboard.
///
/// Modern VIA v11/v12 boards use v2 macro prefixes + delays, but do not support Vial's
/// 16-bit extended macro keycodes (`supports_ext_keycodes = false`).
pub fn effective_macro_protocol(is_sideloaded: bool, via_protocol: u16, vial_protocol: u32) -> u32 {
    if is_sideloaded {
        if via_protocol >= 11 {
            VIAL_PROTOCOL_ADVANCED_MACROS
        } else {
            0
        }
    } else {
        vial_protocol
    }
}

/// Loads and validates a local VIA keyboard definition `.json` file with a strict 4 MiB cap.
pub fn load_sideload_json_file(path: &Path) -> Result<Value, VialError> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if meta.len() > MAX_DECOMPRESSED_DEFINITION_BYTES as u64 {
        return Err(VialError::DefinitionTooLarge {
            actual: meta.len() as usize,
            limit: MAX_DECOMPRESSED_DEFINITION_BYTES,
        });
    }

    let mut bytes = Vec::new();
    file.take(MAX_DECOMPRESSED_DEFINITION_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_DECOMPRESSED_DEFINITION_BYTES {
        return Err(VialError::DefinitionTooLarge {
            actual: bytes.len(),
            limit: MAX_DECOMPRESSED_DEFINITION_BYTES,
        });
    }

    let val: Value = serde_json::from_slice(&bytes)?;
    if !val.is_object() {
        return Err(VialError::InvalidLayout(
            "VIA sideload JSON must be a JSON object.".into(),
        ));
    }
    Ok(val)
}

/// Stateful Vial keyboard session holding the active HID transport and cached snapshot.
pub struct VialKeyboard<T: HidTransport> {
    pub(super) transport: T,
    pub(super) snapshot: KeyboardSnapshot,
    sideload_definition: Option<Value>,
}

impl<T: HidTransport> VialKeyboard<T> {
    /// Opens a keyboard session and performs an initial read-only inspection.
    pub fn open(mut transport: T) -> Result<Self, VialError> {
        let snapshot = inspect_keyboard(&mut transport)?;
        Ok(Self {
            transport,
            snapshot,
            sideload_definition: None,
        })
    }

    /// Opens a keyboard session using a sideloaded VIA `.json` layout definition.
    pub fn open_with_sideload(mut transport: T, definition: Value) -> Result<Self, VialError> {
        let snapshot = inspect_keyboard_with_sideload(&mut transport, Some(definition.clone()))?;
        Ok(Self {
            transport,
            snapshot,
            sideload_definition: Some(definition),
        })
    }

    /// Enables or disables Rust-side Read-Only Safety for this session.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.snapshot.read_only = read_only;
    }

    /// Returns true if Rust-side Read-Only Safety is currently enabled.
    pub fn is_read_only(&self) -> bool {
        self.snapshot.read_only
    }

    /// Returns an error when Read-Only Safety blocks a write, unlock, lock, reset, or restore.
    pub fn ensure_writable(&self) -> Result<(), VialError> {
        if self.snapshot.read_only {
            return Err(VialError::Unsupported(
                "Read-Only Safety is enabled for this keyboard. Turn it off to make changes."
                    .into(),
            ));
        }
        Ok(())
    }

    /// Rejects Vial-only `0xFE` commands on sideloaded VIA keyboards.
    pub(super) fn ensure_not_sideloaded(&self, feature: &str) -> Result<(), VialError> {
        if self.snapshot.is_sideloaded {
            return Err(VialError::Unsupported(format!(
                "{feature} is only supported on Vial keyboards (not sideloaded VIA definitions)."
            )));
        }
        Ok(())
    }

    /// Returns the latest cached snapshot.
    pub fn snapshot(&self) -> &KeyboardSnapshot {
        &self.snapshot
    }

    /// Grants mutable access to the underlying transport (useful for mock testing).
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Re-reads the full keyboard snapshot from the device (preserving `read_only` mode).
    pub fn reload(&mut self) -> Result<&KeyboardSnapshot, VialError> {
        let read_only = self.snapshot.read_only;
        let mut next =
            inspect_keyboard_with_sideload(&mut self.transport, self.sideload_definition.clone())?;
        next.read_only = read_only;
        self.snapshot = next;
        Ok(&self.snapshot)
    }

    /// Parses `snapshot.keyboard_uid` (`"0x..."`) as a 64-bit integer.
    pub fn keyboard_uid_u64(&self) -> Result<u64, VialError> {
        parse_uid_hex(&self.snapshot.keyboard_uid)
    }

    /// Writes a 16-bit keycode at `(layer, row, col)` and updates the cached snapshot.
    pub fn set_keycode(
        &mut self,
        layer: u8,
        row: u8,
        col: u8,
        keycode: u16,
    ) -> Result<KeycodeLabel, VialError> {
        self.ensure_writable()?;
        if layer >= self.snapshot.layers || row >= self.snapshot.rows || col >= self.snapshot.cols {
            return Err(VialError::Protocol(format!(
                "Key position ({layer}, {row}, {col}) is out of bounds ({} layers, {}x{})",
                self.snapshot.layers, self.snapshot.rows, self.snapshot.cols
            )));
        }
        let kc_proto = self.snapshot.effective_keycode_protocol;
        if !self.snapshot.is_sideloaded
            && !self.snapshot.unlocked
            && is_bootloader_keycode(keycode, kc_proto)
        {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning the Bootloader keycode.".into(),
            ));
        }

        let resp = self
            .transport
            .send_recv(&build_via_set_keycode(layer, row, col, keycode))?;
        check_via_reply(&resp, CMD_VIA_SET_KEYCODE)?;
        let label = decode_keycode_for_protocol(keycode, kc_proto);
        self.snapshot.keymap[layer as usize][row as usize][col as usize] = label.clone();
        Ok(label)
    }

    /// Writes one rotary encoder direction (`dir`: `0 = CCW`, `1 = CW`) and updates the cache.
    pub fn set_encoder(
        &mut self,
        layer: u8,
        encoder_index: u8,
        dir: u8,
        keycode: u16,
    ) -> Result<EncoderBinding, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Encoder editing")?;
        if layer >= self.snapshot.layers {
            return Err(VialError::Protocol(format!(
                "Encoder layer {layer} is out of bounds ({})",
                self.snapshot.layers
            )));
        }
        if dir > 1 {
            return Err(VialError::Protocol(format!(
                "Encoder direction must be 0 (CCW) or 1 (CW), got {dir}"
            )));
        }
        let kc_proto = self.snapshot.effective_keycode_protocol;
        if !self.snapshot.unlocked && is_bootloader_keycode(keycode, kc_proto) {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning the Bootloader keycode.".into(),
            ));
        }

        let binding_pos = self.snapshot.encoders[layer as usize]
            .iter()
            .position(|e| e.encoder_index == encoder_index)
            .ok_or_else(|| {
                VialError::Protocol(format!(
                    "Encoder index {encoder_index} does not exist on this keyboard"
                ))
            })?;

        self.transport
            .send_recv(&build_vial_set_encoder(layer, encoder_index, dir, keycode))?;
        let label = decode_keycode_for_protocol(keycode, kc_proto);
        let binding = &mut self.snapshot.encoders[layer as usize][binding_pos];
        if dir == 0 {
            binding.counter_clockwise = label;
        } else {
            binding.clockwise = label;
        }
        Ok(binding.clone())
    }

    /// Writes the packed physical layout options bitfield and updates the cache.
    pub fn set_layout_options(&mut self, value: u32) -> Result<u32, VialError> {
        self.ensure_writable()?;
        let resp = self
            .transport
            .send_recv(&build_via_set_layout_options(value))?;
        check_via_reply(&resp, CMD_VIA_SET_KEYBOARD_VALUE)?;
        self.snapshot.layout_options_value = Some(value);
        self.snapshot.layout_option_values =
            decode_layout_options(&self.snapshot.layout_options, value);
        Ok(value)
    }

    /// Packs selected choice indices using `snapshot.layout_options` and writes them to the keyboard.
    pub fn set_layout_option_values(&mut self, values: &[u32]) -> Result<u32, VialError> {
        self.ensure_writable()?;
        let packed = encode_layout_options(&self.snapshot.layout_options, values)?;
        self.set_layout_options(packed)
    }
}

/// Parses a `"0x..."` hexadecimal keyboard UID into a `u64`.
pub fn parse_uid_hex(uid_str: &str) -> Result<u64, VialError> {
    let trimmed = uid_str
        .strip_prefix("0x")
        .or_else(|| uid_str.strip_prefix("0X"))
        .unwrap_or(uid_str);
    u64::from_str_radix(trimmed, 16)
        .map_err(|_| VialError::Protocol(format!("Invalid keyboard UID format: {uid_str}")))
}

fn layout_option_bit_width(choice_count: usize) -> u32 {
    if choice_count <= 2 {
        1
    } else {
        let max_val = (choice_count - 1) as u32;
        32 - max_val.leading_zeros()
    }
}

/// Unpacks VIA's MSB-first `layout_options` bitfield into one selected choice index per option.
pub fn decode_layout_options(options: &[LayoutOption], packed: u32) -> Vec<u32> {
    let mut values = Vec::with_capacity(options.len());
    let mut total_bits = 0u32;
    for opt in options {
        total_bits = total_bits.saturating_add(layout_option_bit_width(opt.choices.len()));
    }
    let mut remaining_bits = total_bits;
    for opt in options {
        let width = layout_option_bit_width(opt.choices.len());
        remaining_bits = remaining_bits.saturating_sub(width);
        let mask = if width >= 32 {
            u32::MAX
        } else {
            (1u32 << width) - 1
        };
        let raw = if remaining_bits < 32 {
            (packed >> remaining_bits) & mask
        } else {
            0
        };
        let max_choice = opt.choices.len().saturating_sub(1) as u32;
        values.push(raw.min(max_choice));
    }
    values
}

/// Packs one selected choice index per option into VIA's MSB-first `u32` bitfield.
pub fn encode_layout_options(options: &[LayoutOption], values: &[u32]) -> Result<u32, VialError> {
    let mut total_bits = 0u32;
    for opt in options {
        total_bits = total_bits.saturating_add(layout_option_bit_width(opt.choices.len()));
    }
    if total_bits > 32 {
        return Err(VialError::InvalidLayout(format!(
            "Layout options require {total_bits} bits (VIA supports at most 32)"
        )));
    }
    let mut packed = 0u32;
    let mut remaining_bits = total_bits;
    for (idx, opt) in options.iter().enumerate() {
        let width = layout_option_bit_width(opt.choices.len());
        remaining_bits -= width;
        let max_choice = opt.choices.len().saturating_sub(1) as u32;
        let choice = values.get(idx).copied().unwrap_or(0).min(max_choice);
        packed |= choice << remaining_bits;
    }
    Ok(packed)
}
