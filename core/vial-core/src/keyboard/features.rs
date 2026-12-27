use std::collections::BTreeMap;

use crate::dynamic::{AltRepeatKeyEntry, ComboEntry, KeyOverrideEntry, TapDanceEntry};
use crate::error::VialError;
use crate::lighting::{LightingState, LightingUpdate};
use crate::macros::{
    measure_macros as measure_macro_list, normalize_macros_labels, serialize_macros, MacroAction,
    MacroMeasureResult, MacroSaveResult,
};
use crate::protocol::{
    build_via_get_matrix_state, build_via_lighting_save, build_via_lighting_set_u8,
    build_via_macro_set_buffer, build_via_rgblight_set_color, build_vial_dynamic_set_entry,
    build_vial_lock, build_vial_qmk_settings_reset, build_vial_qmk_settings_set,
    build_vial_unlock_poll, build_vial_unlock_start, build_vialrgb_set_mode, check_via_reply,
    parse_via_matrix_state, parse_vial_unlock_poll, UnlockPollResult, BUFFER_FETCH_CHUNK,
    CMD_VIA_GET_KEYBOARD_VALUE, CMD_VIA_LIGHTING_SAVE, CMD_VIA_LIGHTING_SET_VALUE,
    CMD_VIA_MACRO_SET_BUFFER, DYNAMIC_VIAL_ALT_REPEAT_KEY_SET, DYNAMIC_VIAL_COMBO_SET,
    DYNAMIC_VIAL_KEY_OVERRIDE_SET, DYNAMIC_VIAL_TAP_DANCE_SET, MSG_LEN, QMK_BACKLIGHT_BRIGHTNESS,
    QMK_BACKLIGHT_EFFECT, QMK_RGBLIGHT_BRIGHTNESS, QMK_RGBLIGHT_EFFECT, QMK_RGBLIGHT_EFFECT_SPEED,
};
use crate::qmk_settings::encode_qsid_value;
use crate::transport::HidTransport;

use super::inspect::{read_macros_from_transport, read_qmk_settings_from_transport};
use super::VialKeyboard;

impl<T: HidTransport> VialKeyboard<T> {
    /// Measures how many bytes a draft macro list would consume on the connected keyboard.
    pub fn measure_macros(
        &self,
        macros: &[Vec<MacroAction>],
    ) -> Result<MacroMeasureResult, VialError> {
        measure_macro_list(
            macros,
            usize::from(self.snapshot.macro_count),
            usize::from(self.snapshot.macro_memory),
            self.snapshot.effective_macro_protocol,
        )
    }

    /// Re-reads only the macro slots from the keyboard without re-downloading its definition.
    pub fn reload_macros(&mut self) -> Result<MacroSaveResult, VialError> {
        let state = read_macros_from_transport(
            &mut self.transport,
            self.snapshot.effective_macro_protocol,
        )?;
        self.snapshot.macro_count = state.count;
        self.snapshot.macro_memory = state.memory;
        self.snapshot.macro_used_bytes = state.used_bytes;
        self.snapshot.macros = state.macros.clone();
        Ok(MacroSaveResult {
            used_bytes: state.used_bytes,
            total_bytes: usize::from(state.memory),
            macros: state.macros,
        })
    }

    /// Serializes and writes all macro slots to the keyboard (requires the keyboard to be unlocked).
    pub fn set_macros(
        &mut self,
        macros: Vec<Vec<MacroAction>>,
    ) -> Result<MacroSaveResult, VialError> {
        self.ensure_writable()?;
        if self.snapshot.macro_count == 0 || self.snapshot.macro_memory == 0 {
            return Err(VialError::Unsupported(
                "This keyboard does not report any macro storage.".into(),
            ));
        }
        if !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Keyboard must be unlocked before saving macros.".into(),
            ));
        }

        let macro_count = usize::from(self.snapshot.macro_count);
        let total_bytes = usize::from(self.snapshot.macro_memory);
        let macro_proto = self.snapshot.effective_macro_protocol;
        let payload = serialize_macros(&macros, macro_count, macro_proto)?;
        if payload.len() > total_bytes {
            return Err(VialError::Protocol(format!(
                "Macros require {} bytes, which exceeds this keyboard's limit of {total_bytes} bytes.",
                payload.len()
            )));
        }

        let mut offset = 0usize;
        while offset < payload.len() {
            let end = (offset + BUFFER_FETCH_CHUNK).min(payload.len());
            let pkt = build_via_macro_set_buffer(offset as u16, &payload[offset..end])?;
            let resp = self.transport.send_recv(&pkt)?;
            check_via_reply(&resp, CMD_VIA_MACRO_SET_BUFFER)?;
            offset = end;
        }

        let normalized = normalize_macros_labels(&macros, self.snapshot.effective_keycode_protocol);
        self.snapshot.macro_used_bytes = payload.len();
        self.snapshot.macros = normalized.clone();

        Ok(MacroSaveResult {
            used_bytes: payload.len(),
            total_bytes,
            macros: normalized,
        })
    }

    fn send_dynamic_set(
        &mut self,
        sub_cmd: u8,
        idx: u8,
        payload: &[u8],
        label: &str,
    ) -> Result<(), VialError> {
        let pkt = build_vial_dynamic_set_entry(sub_cmd, idx, payload)?;
        let resp = self.transport.send_recv(&pkt)?;
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard rejected {label} slot {idx} (status {})",
                resp[0]
            )));
        }
        Ok(())
    }

    /// Writes one Tap Dance entry (`idx`) and updates the cached snapshot.
    pub fn set_tap_dance(
        &mut self,
        idx: u8,
        entry: TapDanceEntry,
    ) -> Result<TapDanceEntry, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Tap Dance")?;
        if idx >= self.snapshot.tap_dance_count {
            return Err(VialError::Protocol(format!(
                "Tap Dance index {idx} is out of bounds ({})",
                self.snapshot.tap_dance_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Tap Dance.".into(),
            ));
        }
        self.send_dynamic_set(
            DYNAMIC_VIAL_TAP_DANCE_SET,
            idx,
            &normalized.to_bytes(),
            "Tap Dance",
        )?;
        self.snapshot.tap_dance[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Combo entry (`idx`) and updates the cached snapshot.
    pub fn set_combo(&mut self, idx: u8, entry: ComboEntry) -> Result<ComboEntry, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Combos")?;
        if idx >= self.snapshot.combo_count {
            return Err(VialError::Protocol(format!(
                "Combo index {idx} is out of bounds ({})",
                self.snapshot.combo_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Combo.".into(),
            ));
        }
        self.send_dynamic_set(DYNAMIC_VIAL_COMBO_SET, idx, &normalized.to_bytes(), "Combo")?;
        self.snapshot.combos[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Key Override entry (`idx`) and updates the cached snapshot.
    pub fn set_key_override(
        &mut self,
        idx: u8,
        entry: KeyOverrideEntry,
    ) -> Result<KeyOverrideEntry, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Key Overrides")?;
        if idx >= self.snapshot.key_override_count {
            return Err(VialError::Protocol(format!(
                "Key Override index {idx} is out of bounds ({})",
                self.snapshot.key_override_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside a Key Override.".into(),
            ));
        }
        self.send_dynamic_set(
            DYNAMIC_VIAL_KEY_OVERRIDE_SET,
            idx,
            &normalized.to_bytes(),
            "Key Override",
        )?;
        self.snapshot.key_overrides[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Writes one Alt Repeat Key entry (`idx`) and updates the cached snapshot.
    pub fn set_alt_repeat_key(
        &mut self,
        idx: u8,
        entry: AltRepeatKeyEntry,
    ) -> Result<AltRepeatKeyEntry, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Alt Repeat Key")?;
        if idx >= self.snapshot.alt_repeat_key_count {
            return Err(VialError::Protocol(format!(
                "Alt Repeat Key index {idx} is out of bounds ({})",
                self.snapshot.alt_repeat_key_count
            )));
        }
        let normalized = entry.normalized(self.snapshot.vial_protocol);
        if normalized.has_bootloader(self.snapshot.vial_protocol) && !self.snapshot.unlocked {
            return Err(VialError::Protocol(
                "Unlock the keyboard before assigning Bootloader inside an Alt Repeat Key.".into(),
            ));
        }
        self.send_dynamic_set(
            DYNAMIC_VIAL_ALT_REPEAT_KEY_SET,
            idx,
            &normalized.to_bytes(),
            "Alt Repeat Key",
        )?;
        self.snapshot.alt_repeat_keys[usize::from(idx)] = normalized.clone();
        Ok(normalized)
    }

    /// Applies one live lighting setting update and returns the updated lighting state.
    pub fn set_lighting(&mut self, update: LightingUpdate) -> Result<LightingState, VialError> {
        self.ensure_writable()?;
        match update {
            LightingUpdate::BacklightBrightness { value } => {
                let bl = self.snapshot.lighting.backlight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK Backlight is not available.".into())
                })?;
                let resp = self
                    .transport
                    .send_recv(&build_via_lighting_set_u8(QMK_BACKLIGHT_BRIGHTNESS, value))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                bl.brightness = value;
            }
            LightingUpdate::BacklightBreathing { enabled } => {
                let bl = self.snapshot.lighting.backlight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK Backlight is not available.".into())
                })?;
                let resp = self.transport.send_recv(&build_via_lighting_set_u8(
                    QMK_BACKLIGHT_EFFECT,
                    u8::from(enabled),
                ))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                bl.breathing = enabled;
            }
            LightingUpdate::RgblightBrightness { value } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                let resp = self
                    .transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_BRIGHTNESS, value))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                rgb.brightness = value;
            }
            LightingUpdate::RgblightEffect { effect } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                let resp = self
                    .transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_EFFECT, effect))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                rgb.effect = effect;
            }
            LightingUpdate::RgblightSpeed { value } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                let resp = self
                    .transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_EFFECT_SPEED, value))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                rgb.speed = value;
            }
            LightingUpdate::RgblightColor { hue, sat, val } => {
                let rgb = self.snapshot.lighting.rgblight.as_mut().ok_or_else(|| {
                    VialError::Unsupported("QMK RGBLight is not available.".into())
                })?;
                let br_resp = self
                    .transport
                    .send_recv(&build_via_lighting_set_u8(QMK_RGBLIGHT_BRIGHTNESS, val))?;
                check_via_reply(&br_resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                rgb.brightness = val;
                let col_resp = self
                    .transport
                    .send_recv(&build_via_rgblight_set_color(hue, sat))?;
                check_via_reply(&col_resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                rgb.hue = hue;
                rgb.sat = sat;
            }
            LightingUpdate::VialRgbMode { mode } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                let resp = self.transport.send_recv(&build_vialrgb_set_mode(
                    mode, vrgb.speed, vrgb.hue, vrgb.sat, vrgb.val,
                ))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                vrgb.mode = mode;
            }
            LightingUpdate::VialRgbSpeed { value } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                let resp = self.transport.send_recv(&build_vialrgb_set_mode(
                    vrgb.mode, value, vrgb.hue, vrgb.sat, vrgb.val,
                ))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                vrgb.speed = value;
            }
            LightingUpdate::VialRgbColor { hue, sat, val } => {
                let vrgb =
                    self.snapshot.lighting.vialrgb.as_mut().ok_or_else(|| {
                        VialError::Unsupported("VialRGB is not available.".into())
                    })?;
                let clamped_val = val.min(vrgb.maximum_brightness);
                let resp = self.transport.send_recv(&build_vialrgb_set_mode(
                    vrgb.mode,
                    vrgb.speed,
                    hue,
                    sat,
                    clamped_val,
                ))?;
                check_via_reply(&resp, CMD_VIA_LIGHTING_SET_VALUE)?;
                vrgb.hue = hue;
                vrgb.sat = sat;
                vrgb.val = clamped_val;
            }
        }
        Ok(self.snapshot.lighting.clone())
    }

    /// Saves current lighting settings to keyboard EEPROM.
    pub fn save_lighting(&mut self) -> Result<(), VialError> {
        self.ensure_writable()?;
        let resp = self.transport.send_recv(&build_via_lighting_save())?;
        check_via_reply(&resp, CMD_VIA_LIGHTING_SAVE)?;
        Ok(())
    }

    /// Writes one QMK Setting (`qsid`) to the keyboard and updates the cached snapshot.
    pub fn set_qmk_setting(&mut self, qsid: u16, value: u32) -> Result<u32, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("QMK Settings")?;
        if !self.snapshot.supported_qmk_settings.contains(&qsid) {
            return Err(VialError::Unsupported(format!(
                "QMK setting {qsid} is not supported by this keyboard."
            )));
        }
        let encoded = encode_qsid_value(qsid, value)?;
        let pkt = build_vial_qmk_settings_set(qsid, &encoded)?;
        let resp = self.transport.send_recv(&pkt)?;
        if resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard rejected QMK setting {qsid} (status {})",
                resp[0]
            )));
        }
        self.snapshot.qmk_settings.insert(qsid, value);
        Ok(value)
    }

    /// Resets all QMK Settings to firmware defaults and reloads their current values.
    pub fn reset_qmk_settings(&mut self) -> Result<BTreeMap<u16, u32>, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("QMK Settings")?;
        let reset_resp = self.transport.send_recv(&build_vial_qmk_settings_reset())?;
        if reset_resp[0] != 0 {
            return Err(VialError::Protocol(format!(
                "Keyboard rejected QMK Settings reset (status {})",
                reset_resp[0]
            )));
        }
        let (supported, values) =
            read_qmk_settings_from_transport(&mut self.transport, self.snapshot.vial_protocol)?;
        self.snapshot.supported_qmk_settings = supported;
        self.snapshot.qmk_settings = values.clone();
        Ok(values)
    }

    /// Begins the Vial security unlock sequence and returns the first poll status.
    pub fn unlock_start(&mut self) -> Result<UnlockPollResult, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Security unlock")?;
        self.transport.send_recv(&build_vial_unlock_start())?;
        self.unlock_poll()
    }

    /// Polls the Vial security unlock countdown and updates cached lock flags.
    pub fn unlock_poll(&mut self) -> Result<UnlockPollResult, VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Security unlock")?;
        let resp = self.transport.send_recv(&build_vial_unlock_poll())?;
        let poll = parse_vial_unlock_poll(&resp);
        self.snapshot.unlocked = poll.unlocked;
        self.snapshot.unlock_in_progress = poll.unlock_in_progress;
        Ok(poll)
    }

    /// Re-locks the keyboard immediately and updates cached lock flags.
    pub fn lock(&mut self) -> Result<(), VialError> {
        self.ensure_writable()?;
        self.ensure_not_sideloaded("Security lock")?;
        self.transport.send_recv(&build_vial_lock())?;
        self.snapshot.unlocked = false;
        self.snapshot.unlock_in_progress = false;
        Ok(())
    }

    /// Reads the live switch matrix (`rows x cols` booleans) from the keyboard.
    ///
    /// Supports both VIA v9 (single packet starting at byte 2) and VIA v12+ (chunked at byte 3).
    pub fn poll_matrix(&mut self) -> Result<Vec<Vec<bool>>, VialError> {
        let total_rows = self.snapshot.rows as usize;
        let cols = self.snapshot.cols as usize;
        let row_bytes = cols.div_ceil(8);
        if row_bytes == 0 {
            return Ok(vec![Vec::new(); total_rows]);
        }

        let mut matrix = Vec::with_capacity(total_rows);
        if self.snapshot.via_protocol < 12 {
            // VIA v9 returns as many rows as fit starting at byte 2 in a single packet.
            let max_rows = ((MSG_LEN - 2) / row_bytes).min(total_rows);
            let resp = self.transport.send_recv(&build_via_get_matrix_state(0))?;
            check_via_reply(&resp, CMD_VIA_GET_KEYBOARD_VALUE)?;
            matrix.extend(parse_via_matrix_state(&resp, 2, max_rows, cols));
        } else {
            // VIA v12+ pages rows using byte 2 as row offset and starts data at byte 3.
            let rows_per_packet = (28 / row_bytes).max(1);
            let mut row_offset = 0usize;
            while row_offset < total_rows {
                let take = (total_rows - row_offset).min(rows_per_packet);
                let resp = self
                    .transport
                    .send_recv(&build_via_get_matrix_state(row_offset as u8))?;
                check_via_reply(&resp, CMD_VIA_GET_KEYBOARD_VALUE)?;
                matrix.extend(parse_via_matrix_state(&resp, 3, take, cols));
                row_offset += take;
            }
        }

        // Pad any missing trailing rows so callers always receive exact rows x cols dimensions.
        while matrix.len() < total_rows {
            matrix.push(vec![false; cols]);
        }
        Ok(matrix)
    }
}
