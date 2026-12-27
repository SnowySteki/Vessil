//! Safe import and export for Vial `.vil` backup files (JSON format).
//!
//! Saves always write to a sibling temporary file, flush to disk, and atomically replace
//! the destination (with retry on Windows file locks) so an existing backup is never corrupted.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dynamic::{
    is_bootloader_keycode, AltRepeatKeyEntry, ComboEntry, KeyOverrideEntry, TapDanceEntry,
};
use crate::error::VialError;
use crate::keyboard::{parse_uid_hex, KeyboardSnapshot, VialKeyboard};
use crate::keycodes::parse_keycode_for_protocol;
use crate::macros::{macros_to_vil_values, serialize_macros, vil_values_to_macros};
use crate::protocol::MAX_VIL_FILE_BYTES;
use crate::transport::HidTransport;

/// Standard Vial `.vil` backup JSON schema (version 1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VilBackup {
    pub version: u32,
    pub uid: u64,
    #[serde(default)]
    pub layout_options: i64,
    /// Per-layer list of encoder bindings, each encoded as `[CCW, CW]`.
    #[serde(default)]
    pub encoder_layout: Vec<Vec<Vec<Value>>>,
    /// 3D keymap array indexed as `[layer][row][col]`.
    pub layout: Vec<Vec<Vec<Value>>>,
    #[serde(default, rename = "macro")]
    pub macros: Vec<Value>,
    #[serde(default)]
    pub tap_dance: Vec<Value>,
    #[serde(default)]
    pub combo: Vec<Value>,
    #[serde(default)]
    pub key_override: Vec<Value>,
    #[serde(default)]
    pub alt_repeat_key: Vec<Value>,
    #[serde(default)]
    pub settings: BTreeMap<String, u32>,
    #[serde(default)]
    pub vial_protocol: Option<i64>,
    #[serde(default)]
    pub via_protocol: Option<i64>,
}

/// Summary returned after restoring a `.vil` backup onto a keyboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreSummary {
    pub keys_updated: usize,
    pub encoders_updated: usize,
    pub layout_options_updated: bool,
    pub skipped_out_of_bounds: usize,
    #[serde(default)]
    pub macros_updated: usize,
    #[serde(default)]
    pub macros_skipped_locked: bool,
    #[serde(default)]
    pub tap_dances_updated: usize,
    #[serde(default)]
    pub combos_updated: usize,
    #[serde(default)]
    pub key_overrides_updated: usize,
    #[serde(default)]
    pub alt_repeat_keys_updated: usize,
    #[serde(default)]
    pub settings_updated: usize,
}

fn parse_backup_uid_hex(uid_str: &str) -> Result<u64, VialError> {
    parse_uid_hex(uid_str)
        .map_err(|_| VialError::InvalidBackup(format!("Invalid keyboard UID: {uid_str}")))
}

/// Converts the current keyboard snapshot into a pretty-printed `.vil` JSON string.
pub fn export_vil_to_string(snapshot: &KeyboardSnapshot) -> Result<String, VialError> {
    let uid = parse_backup_uid_hex(&snapshot.keyboard_uid)?;
    let layout_options = snapshot.layout_options_value.map(i64::from).unwrap_or(-1);

    let layout: Vec<Vec<Vec<Value>>> = snapshot
        .keymap
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|kc| Value::String(kc.qmk_id.clone()))
                        .collect()
                })
                .collect()
        })
        .collect();

    let encoder_layout: Vec<Vec<Vec<Value>>> = snapshot
        .encoders
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|enc| {
                    vec![
                        Value::String(enc.counter_clockwise.qmk_id.clone()),
                        Value::String(enc.clockwise.qmk_id.clone()),
                    ]
                })
                .collect()
        })
        .collect();

    let backup = VilBackup {
        version: 1,
        uid,
        layout_options,
        encoder_layout,
        layout,
        macros: macros_to_vil_values(&snapshot.macros),
        tap_dance: snapshot
            .tap_dance
            .iter()
            .map(TapDanceEntry::to_vil_value)
            .collect(),
        combo: snapshot
            .combos
            .iter()
            .map(ComboEntry::to_vil_value)
            .collect(),
        key_override: snapshot
            .key_overrides
            .iter()
            .map(KeyOverrideEntry::to_vil_value)
            .collect(),
        alt_repeat_key: snapshot
            .alt_repeat_keys
            .iter()
            .map(AltRepeatKeyEntry::to_vil_value)
            .collect(),
        settings: snapshot
            .qmk_settings
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect(),
        vial_protocol: Some(i64::from(snapshot.vial_protocol)),
        via_protocol: Some(i64::from(snapshot.via_protocol)),
    };

    Ok(serde_json::to_string_pretty(&backup)?)
}

/// Saves a keyboard snapshot to `path` using a sibling temp file and atomic replacement.
pub fn save_vil_file_atomic(snapshot: &KeyboardSnapshot, path: &Path) -> Result<(), VialError> {
    let json_text = export_vil_to_string(snapshot)?;
    if json_text.len() > MAX_VIL_FILE_BYTES {
        return Err(VialError::InvalidBackup(format!(
            "Exported backup is too large ({} bytes, limit {MAX_VIL_FILE_BYTES})",
            json_text.len()
        )));
    }

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.vil");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    // Create a unique sibling temp file exclusively so concurrent saves cannot overwrite each other.
    let (mut file, tmp_path) = loop {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{stem}.{}.{nanos}.{seq}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(f) => break (f, candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };

    // Write and flush completely before replacing the target file; always remove temp file on error.
    let write_res = (|| -> std::io::Result<()> {
        file.write_all(json_text.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }

    if let Err(err) = replace_file_atomic(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }

    Ok(())
}

#[cfg(windows)]
fn replace_file_atomic(tmp_path: &Path, dest_path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::thread;
    use std::time::Duration;

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;

    extern "system" {
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            dw_flags: u32,
        ) -> i32;
    }

    fn to_wide_null(path: &Path) -> Vec<u16> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        wide
    }

    let src = to_wide_null(tmp_path);
    let dst = to_wide_null(dest_path);
    let mut last_err = std::io::Error::other("Unknown file replace error");

    for attempt in 0..5 {
        // SAFETY: Both slices are valid, null-terminated UTF-16 paths that stay alive during the call.
        let ok = unsafe {
            MoveFileExW(
                src.as_ptr(),
                dst.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }

        last_err = std::io::Error::last_os_error();
        let code = last_err.raw_os_error().unwrap_or(0);
        if (code == ERROR_ACCESS_DENIED || code == ERROR_SHARING_VIOLATION) && attempt < 4 {
            thread::sleep(Duration::from_millis(50));
            continue;
        }
        break;
    }

    Err(last_err)
}

#[cfg(not(windows))]
fn replace_file_atomic(tmp_path: &Path, dest_path: &Path) -> std::io::Result<()> {
    fs::rename(tmp_path, dest_path)
}

/// Loads and validates a `.vil` file with a strict byte cap (`MAX_VIL_FILE_BYTES`).
pub fn load_vil_file(path: &Path) -> Result<VilBackup, VialError> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if meta.len() > MAX_VIL_FILE_BYTES as u64 {
        return Err(VialError::InvalidBackup(format!(
            "File is too large ({} bytes, limit is {MAX_VIL_FILE_BYTES} bytes)",
            meta.len()
        )));
    }

    let mut bytes = Vec::new();
    file.take(MAX_VIL_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_VIL_FILE_BYTES {
        return Err(VialError::InvalidBackup(format!(
            "File exceeds safety limit of {MAX_VIL_FILE_BYTES} bytes"
        )));
    }

    let text = String::from_utf8(bytes)
        .map_err(|_| VialError::InvalidBackup("File is not valid UTF-8 text".into()))?;
    parse_vil_str(&text)
}

fn parse_vil_str(text: &str) -> Result<VilBackup, VialError> {
    let backup: VilBackup = serde_json::from_str(text)?;
    if backup.version != 1 {
        return Err(VialError::InvalidBackup(format!(
            "Unsupported .vil backup version {} (expected 1)",
            backup.version
        )));
    }
    Ok(backup)
}

/// Interprets one JSON keycode entry from `.vil`.
/// Returns `Ok(None)` for unused matrix slots (`-1` or `null`).
fn parse_vil_keycode_value(val: &Value, vial_protocol: u32) -> Result<Option<u16>, VialError> {
    match val {
        Value::Null => Ok(None),
        Value::Number(n) => {
            if let Some(signed) = n.as_i64() {
                if signed == -1 {
                    return Ok(None);
                }
                if (0..=i64::from(u16::MAX)).contains(&signed) {
                    return Ok(Some(signed as u16));
                }
            }
            Err(VialError::InvalidBackup(format!(
                "Invalid numeric keycode in backup: {val}"
            )))
        }
        Value::String(s) => {
            let code = parse_keycode_for_protocol(s, vial_protocol)?;
            Ok(Some(code))
        }
        _ => Err(VialError::InvalidBackup(format!(
            "Unexpected keycode entry in backup: {val}"
        ))),
    }
}

/// Applies a parsed `.vil` backup to an open keyboard session.
///
/// Validates **all** sections into an in-memory plan before sending a single write command,
/// and only writes values that differ from the current keyboard state.
pub fn apply_vil_backup<T: HidTransport>(
    kb: &mut VialKeyboard<T>,
    backup: &VilBackup,
    ignore_uid: bool,
) -> Result<RestoreSummary, VialError> {
    kb.ensure_writable()?;

    let current_uid = kb.keyboard_uid_u64()?;
    if !ignore_uid && backup.uid != current_uid {
        return Err(VialError::InvalidBackup(format!(
            "This backup is for a different keyboard (backup UID 0x{:016X}, connected UID 0x{current_uid:016X})",
            backup.uid
        )));
    }

    let snap = kb.snapshot();
    let kc_proto = snap.effective_keycode_protocol;
    let macro_proto = snap.effective_macro_protocol;
    let vial_protocol = snap.vial_protocol;
    let is_sideloaded = snap.is_sideloaded;
    let unlocked = snap.unlocked;

    let mut skipped_out_of_bounds = 0usize;

    // --- Phase 1: Parse and validate EVERY section before touching keyboard EEPROM ---

    // 1. Layout options
    let pending_layout_options = if backup.layout_options >= 0 && !snap.layout_options.is_empty() {
        let next_opts = u32::try_from(backup.layout_options).map_err(|_| {
            VialError::InvalidBackup(format!(
                "layout_options value {} is out of 32-bit range",
                backup.layout_options
            ))
        })?;
        if snap.layout_options_value != Some(next_opts) {
            Some(next_opts)
        } else {
            None
        }
    } else {
        None
    };

    // 2. Keymap entries
    let layers = snap.layers as usize;
    let rows = snap.rows as usize;
    let cols = snap.cols as usize;
    let mut pending_keys: Vec<(u8, u8, u8, u16)> = Vec::new();
    for (l, layer_rows) in backup.layout.iter().enumerate() {
        if l >= layers {
            skipped_out_of_bounds += layer_rows.iter().map(std::vec::Vec::len).sum::<usize>();
            continue;
        }
        for (r, row_vals) in layer_rows.iter().enumerate() {
            if r >= rows {
                skipped_out_of_bounds += row_vals.len();
                continue;
            }
            for (c, val) in row_vals.iter().enumerate() {
                if c >= cols {
                    skipped_out_of_bounds += 1;
                    continue;
                }
                let Some(next_code) = parse_vil_keycode_value(val, kc_proto)? else {
                    continue;
                };
                if snap.keymap[l][r][c].code != next_code {
                    if !is_sideloaded && !unlocked && is_bootloader_keycode(next_code, kc_proto) {
                        return Err(VialError::Protocol(format!(
                            "Unlock the keyboard before restoring Bootloader keycode at layer {l} ({r},{c})."
                        )));
                    }
                    pending_keys.push((l as u8, r as u8, c as u8, next_code));
                }
            }
        }
    }

    // 3. Rotary encoder bindings ([CCW, CW])
    let mut pending_encoders: Vec<(u8, u8, u8, u16)> = Vec::new();
    for (l, layer_encoders) in backup.encoder_layout.iter().enumerate() {
        if l >= layers {
            skipped_out_of_bounds += layer_encoders.len();
            continue;
        }
        let known_encoders = &snap.encoders[l];
        for (enc_pos, pair) in layer_encoders.iter().enumerate() {
            let Some(existing) = known_encoders.get(enc_pos) else {
                skipped_out_of_bounds += 1;
                continue;
            };
            if let Some(ccw_val) = pair.first() {
                if let Some(next_ccw) = parse_vil_keycode_value(ccw_val, kc_proto)? {
                    if existing.counter_clockwise.code != next_ccw {
                        if !is_sideloaded && !unlocked && is_bootloader_keycode(next_ccw, kc_proto)
                        {
                            return Err(VialError::Protocol(format!(
                                "Unlock the keyboard before restoring Bootloader keycode on encoder {} CCW (layer {l}).",
                                existing.encoder_index
                            )));
                        }
                        pending_encoders.push((l as u8, existing.encoder_index, 0, next_ccw));
                    }
                }
            }
            if let Some(cw_val) = pair.get(1) {
                if let Some(next_cw) = parse_vil_keycode_value(cw_val, kc_proto)? {
                    if existing.clockwise.code != next_cw {
                        if !is_sideloaded && !unlocked && is_bootloader_keycode(next_cw, kc_proto) {
                            return Err(VialError::Protocol(format!(
                                "Unlock the keyboard before restoring Bootloader keycode on encoder {} CW (layer {l}).",
                                existing.encoder_index
                            )));
                        }
                        pending_encoders.push((l as u8, existing.encoder_index, 1, next_cw));
                    }
                }
            }
        }
    }

    // 4. Macros (validate parsing & memory fit up front; skip writing if locked)
    let macro_count = usize::from(snap.macro_count);
    let macro_memory = usize::from(snap.macro_memory);
    let mut pending_macros: Option<(Vec<Vec<crate::macros::MacroAction>>, usize)> = None;
    let mut macros_skipped_locked = false;
    if !backup.macros.is_empty() && macro_count > 0 && macro_memory > 0 {
        let parsed_macros = vil_values_to_macros(&backup.macros, macro_count, kc_proto)?;
        let current_bytes = serialize_macros(&snap.macros, macro_count, macro_proto)?;
        let next_bytes = serialize_macros(&parsed_macros, macro_count, macro_proto)?;
        if next_bytes.len() > macro_memory {
            return Err(VialError::InvalidBackup(format!(
                "Macros in backup require {} bytes (keyboard limit is {macro_memory} bytes)",
                next_bytes.len()
            )));
        }
        if next_bytes != current_bytes {
            let changed_slots = snap
                .macros
                .iter()
                .zip(parsed_macros.iter())
                .filter(|(a, b)| a != b)
                .count();
            if unlocked {
                pending_macros = Some((parsed_macros, changed_slots));
            } else {
                macros_skipped_locked = true;
            }
        }
    }

    // 5. Dynamic entries (Tap Dance, Combos, Key Overrides, Alt Repeat Key)
    let td_count = usize::from(snap.tap_dance_count);
    if backup.tap_dance.len() > td_count {
        skipped_out_of_bounds += backup.tap_dance.len() - td_count;
    }
    let mut pending_td = Vec::new();
    for (idx, val) in backup.tap_dance.iter().take(td_count).enumerate() {
        let entry = TapDanceEntry::from_vil_value(val, vial_protocol)?;
        if snap.tap_dance[idx] != entry {
            if entry.has_bootloader(vial_protocol) && !unlocked {
                return Err(VialError::Protocol(format!(
                    "Unlock the keyboard before restoring Bootloader inside Tap Dance {idx}."
                )));
            }
            pending_td.push((idx as u8, entry));
        }
    }

    let combo_count = usize::from(snap.combo_count);
    if backup.combo.len() > combo_count {
        skipped_out_of_bounds += backup.combo.len() - combo_count;
    }
    let mut pending_combos = Vec::new();
    for (idx, val) in backup.combo.iter().take(combo_count).enumerate() {
        let entry = ComboEntry::from_vil_value(val, vial_protocol)?;
        if snap.combos[idx] != entry {
            if entry.has_bootloader(vial_protocol) && !unlocked {
                return Err(VialError::Protocol(format!(
                    "Unlock the keyboard before restoring Bootloader inside Combo {idx}."
                )));
            }
            pending_combos.push((idx as u8, entry));
        }
    }

    let ko_count = usize::from(snap.key_override_count);
    if backup.key_override.len() > ko_count {
        skipped_out_of_bounds += backup.key_override.len() - ko_count;
    }
    let mut pending_ko = Vec::new();
    for (idx, val) in backup.key_override.iter().take(ko_count).enumerate() {
        let entry = KeyOverrideEntry::from_vil_value(val, vial_protocol)?;
        if snap.key_overrides[idx] != entry {
            if entry.has_bootloader(vial_protocol) && !unlocked {
                return Err(VialError::Protocol(format!(
                    "Unlock the keyboard before restoring Bootloader inside Key Override {idx}."
                )));
            }
            pending_ko.push((idx as u8, entry));
        }
    }

    let arep_count = usize::from(snap.alt_repeat_key_count);
    if backup.alt_repeat_key.len() > arep_count {
        skipped_out_of_bounds += backup.alt_repeat_key.len() - arep_count;
    }
    let mut pending_arep = Vec::new();
    for (idx, val) in backup.alt_repeat_key.iter().take(arep_count).enumerate() {
        let entry = AltRepeatKeyEntry::from_vil_value(val, vial_protocol)?;
        if snap.alt_repeat_keys[idx] != entry {
            if entry.has_bootloader(vial_protocol) && !unlocked {
                return Err(VialError::Protocol(format!(
                    "Unlock the keyboard before restoring Bootloader inside Alt Repeat Key {idx}."
                )));
            }
            pending_arep.push((idx as u8, entry));
        }
    }

    // 6. Supported QMK Settings
    let mut pending_settings = Vec::new();
    for (k, &val) in &backup.settings {
        let Ok(qsid) = k.parse::<u16>() else {
            continue;
        };
        if !snap.supported_qmk_settings.contains(&qsid) {
            continue;
        }
        if snap.qmk_settings.get(&qsid).copied() != Some(val) {
            // Validate value fits field byte width before starting any writes.
            crate::qmk_settings::encode_qsid_value(qsid, val)?;
            pending_settings.push((qsid, val));
        }
    }

    // --- Phase 2: All sections validated — apply changes ---
    let mut summary = RestoreSummary {
        keys_updated: 0,
        encoders_updated: 0,
        layout_options_updated: false,
        skipped_out_of_bounds,
        macros_updated: 0,
        macros_skipped_locked,
        tap_dances_updated: 0,
        combos_updated: 0,
        key_overrides_updated: 0,
        alt_repeat_keys_updated: 0,
        settings_updated: 0,
    };

    if let Some(next_opts) = pending_layout_options {
        kb.set_layout_options(next_opts)?;
        summary.layout_options_updated = true;
    }
    for (l, r, c, code) in pending_keys {
        kb.set_keycode(l, r, c, code)?;
        summary.keys_updated += 1;
    }
    for (l, enc_idx, dir, code) in pending_encoders {
        kb.set_encoder(l, enc_idx, dir, code)?;
        summary.encoders_updated += 1;
    }
    if let Some((parsed_macros, changed_slots)) = pending_macros {
        kb.set_macros(parsed_macros)?;
        summary.macros_updated = changed_slots;
    }
    for (idx, entry) in pending_td {
        kb.set_tap_dance(idx, entry)?;
        summary.tap_dances_updated += 1;
    }
    for (idx, entry) in pending_combos {
        kb.set_combo(idx, entry)?;
        summary.combos_updated += 1;
    }
    for (idx, entry) in pending_ko {
        kb.set_key_override(idx, entry)?;
        summary.key_overrides_updated += 1;
    }
    for (idx, entry) in pending_arep {
        kb.set_alt_repeat_key(idx, entry)?;
        summary.alt_repeat_keys_updated += 1;
    }
    for (qsid, val) in pending_settings {
        kb.set_qmk_setting(qsid, val)?;
        summary.settings_updated += 1;
    }

    Ok(summary)
}

/// Helper used by tests and diagnostics to create a temp path safely inside the OS temp folder.
#[cfg(test)]
fn test_temp_path(name: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("vial_newui_{}_{nanos}_{name}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockVialKeyboard;

    #[test]
    fn atomic_save_overwrite_load_and_restore_round_trip() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        kb.set_keycode(0, 1, 0, 0x0004).expect("edit key"); // KC_A
        kb.set_encoder(0, 0, 0, 0x00A8).expect("edit ccw"); // KC_MUTE
        kb.set_layout_options(1).expect("edit opts");

        let path = test_temp_path("roundtrip.vil");
        save_vil_file_atomic(kb.snapshot(), &path).expect("initial atomic save");
        // Overwrite the same file atomically
        save_vil_file_atomic(kb.snapshot(), &path).expect("atomic overwrite");

        let loaded = load_vil_file(&path).expect("load backup");
        let _ = fs::remove_file(&path);

        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.layout_options, 1);

        // Restore onto a fresh mock keyboard
        let mut fresh = VialKeyboard::open(MockVialKeyboard::new()).expect("open fresh mock");
        let summary = apply_vil_backup(&mut fresh, &loaded, false).expect("restore backup");
        assert_eq!(summary.keys_updated, 1);
        assert_eq!(summary.encoders_updated, 1);
        assert!(summary.layout_options_updated);
        assert_eq!(summary.skipped_out_of_bounds, 0);
        assert_eq!(fresh.snapshot().keymap[0][1][0].qmk_id, "KC_A");
        assert_eq!(
            fresh.snapshot().encoders[0][0].counter_clockwise.qmk_id,
            "KC_MUTE"
        );
        assert_eq!(fresh.snapshot().layout_options_value, Some(1));
    }

    #[test]
    fn rejects_uid_mismatch_unless_ignored() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        let mut backup = parse_vil_str(&export_vil_to_string(kb.snapshot()).unwrap()).unwrap();
        backup.uid = 0xDEAD_BEEF;

        assert!(apply_vil_backup(&mut kb, &backup, false).is_err());
        let summary = apply_vil_backup(&mut kb, &backup, true).expect("ignore uid");
        assert_eq!(summary.keys_updated, 0);
    }

    #[test]
    fn skips_minus_one_slots_and_parses_legacy_aliases() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        let raw = format!(
            r#"{{
                "version": 1,
                "uid": {},
                "layout_options": -1,
                "layout": [[[-1, "KC_BSPACE", null]]],
                "encoder_layout": [[["KC_AUDIO_MUTE", "KC_ENTER"]]]
            }}"#,
            kb.keyboard_uid_u64().unwrap()
        );
        let backup = parse_vil_str(&raw).expect("parse legacy backup");
        let summary = apply_vil_backup(&mut kb, &backup, false).expect("apply legacy backup");
        assert_eq!(summary.keys_updated, 1);
        assert_eq!(summary.encoders_updated, 2);
        assert!(!summary.layout_options_updated);
        assert_eq!(kb.snapshot().keymap[0][0][1].qmk_id, "KC_BSPC");
        assert_eq!(
            kb.snapshot().encoders[0][0].counter_clockwise.qmk_id,
            "KC_MUTE"
        );
        assert_eq!(kb.snapshot().encoders[0][0].clockwise.qmk_id, "KC_ENT");
    }

    #[test]
    fn rejects_oversized_vil_file() {
        let path = test_temp_path("oversized.vil");
        {
            let mut f = File::create(&path).expect("create temp");
            let buf = vec![b' '; MAX_VIL_FILE_BYTES + 16];
            f.write_all(&buf).expect("write oversized");
        }
        let err = load_vil_file(&path).expect_err("should reject oversized .vil");
        let _ = fs::remove_file(&path);
        assert!(matches!(err, VialError::InvalidBackup(_)));
    }

    #[test]
    fn vil_backup_restores_macros_only_when_unlocked() {
        use crate::macros::MacroAction;

        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        kb.unlock_start().expect("unlock start");
        for _ in 0..20 {
            if kb.unlock_poll().expect("unlock poll").unlocked {
                break;
            }
        }

        let mut updated_macros = kb.snapshot().macros.clone();
        updated_macros[2] = vec![MacroAction::Text {
            text: "saved".into(),
        }];
        kb.set_macros(updated_macros).expect("set macros");
        kb.set_keycode(0, 0, 2, 0x7702).expect("set M2 key");

        let exported = export_vil_to_string(kb.snapshot()).expect("export vil");
        let parsed = parse_vil_str(&exported).expect("parse exported vil");

        // Fresh locked keyboard should restore keymap (including M2) and report macros skipped.
        let mut locked_fresh = VialKeyboard::open(MockVialKeyboard::new()).expect("open locked");
        let locked_summary =
            apply_vil_backup(&mut locked_fresh, &parsed, false).expect("apply while locked");
        assert_eq!(locked_summary.keys_updated, 1);
        assert_eq!(locked_summary.macros_updated, 0);
        assert!(locked_summary.macros_skipped_locked);
        assert_eq!(locked_fresh.snapshot().keymap[0][0][2].qmk_id, "M2");

        // Unlocking and re-applying should restore the changed macro slot.
        locked_fresh.unlock_start().expect("unlock start");
        for _ in 0..20 {
            if locked_fresh.unlock_poll().expect("unlock poll").unlocked {
                break;
            }
        }
        let unlocked_summary =
            apply_vil_backup(&mut locked_fresh, &parsed, false).expect("apply while unlocked");
        assert_eq!(unlocked_summary.keys_updated, 0);
        assert_eq!(unlocked_summary.macros_updated, 1);
        assert!(!unlocked_summary.macros_skipped_locked);
        assert_eq!(
            locked_fresh.snapshot().macros[2],
            vec![MacroAction::Text {
                text: "saved".into()
            }]
        );
    }

    #[test]
    fn vil_backup_restores_dynamic_entries_and_qmk_settings() {
        use crate::keycodes::decode_keycode_for_protocol;

        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");

        let mut td = kb.snapshot().tap_dance[2].clone();
        td.on_tap = decode_keycode_for_protocol(0x0004, 6);
        td.tapping_term = 250;
        kb.set_tap_dance(2, td.clone()).expect("set td");

        let mut combo = kb.snapshot().combos[2].clone();
        combo.key1 = decode_keycode_for_protocol(0x0004, 6);
        combo.key2 = decode_keycode_for_protocol(0x0005, 6);
        combo.output = decode_keycode_for_protocol(0x0028, 6);
        kb.set_combo(2, combo.clone()).expect("set combo");

        let mut ko = kb.snapshot().key_overrides[2].clone();
        ko.trigger = decode_keycode_for_protocol(0x002A, 6);
        ko.replacement = decode_keycode_for_protocol(0x004C, 6);
        ko.trigger_mods = 0x02;
        ko.options = 0x80;
        kb.set_key_override(2, ko.clone()).expect("set ko");

        let mut arep = kb.snapshot().alt_repeat_keys[2].clone();
        arep.keycode = decode_keycode_for_protocol(0x0006, 6);
        arep.alt_keycode = decode_keycode_for_protocol(0x0007, 6);
        arep.options = 0x08;
        kb.set_alt_repeat_key(2, arep.clone()).expect("set arep");

        kb.set_qmk_setting(7, 235).expect("set tapping term");

        let exported = export_vil_to_string(kb.snapshot()).expect("export vil");
        let parsed = parse_vil_str(&exported).expect("parse vil");

        let mut fresh = VialKeyboard::open(MockVialKeyboard::new()).expect("open fresh mock");
        let summary = apply_vil_backup(&mut fresh, &parsed, false).expect("apply backup");
        assert_eq!(summary.tap_dances_updated, 1);
        assert_eq!(summary.combos_updated, 1);
        assert_eq!(summary.key_overrides_updated, 1);
        assert_eq!(summary.alt_repeat_keys_updated, 1);
        assert_eq!(summary.settings_updated, 1);
        assert_eq!(fresh.snapshot().tap_dance[2], td);
        assert_eq!(fresh.snapshot().combos[2], combo);
        assert_eq!(fresh.snapshot().key_overrides[2], ko);
        assert_eq!(fresh.snapshot().alt_repeat_keys[2], arep);
        assert_eq!(fresh.snapshot().qmk_settings.get(&7).copied(), Some(235));
    }

    #[test]
    fn accepts_upstream_negative_protocol_and_validates_before_writing() {
        let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
        let raw = format!(
            r#"{{
                "version": 1,
                "uid": {},
                "vial_protocol": -1,
                "via_protocol": 12,
                "layout": [[["KC_Z"]]],
                "tap_dance": [["KC_A", "KC_B", "KC_C", "KC_D", 200], ["BAD_ENTRY"]]
            }}"#,
            kb.keyboard_uid_u64().unwrap()
        );
        let parsed = parse_vil_str(&raw).expect("negative protocol must deserialize");
        assert_eq!(parsed.vial_protocol, Some(-1));

        let orig_key = kb.snapshot().keymap[0][0][0].qmk_id.clone();
        assert!(apply_vil_backup(&mut kb, &parsed, false).is_err());
        // Pre-write validation must prevent earlier keymap writes from running.
        assert_eq!(kb.snapshot().keymap[0][0][0].qmk_id, orig_key);
    }
}
