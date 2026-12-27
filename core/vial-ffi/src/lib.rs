//! Thin C-ABI bridge (`vial_core.dll` / `libvial_core.dylib`) for WinUI 3 and future AppKit UIs.
//!
//! Every exported function catches Rust panics and returns a heap-allocated UTF-8 JSON string:
//! - On success: `{"ok":true,"data":...}`
//! - On failure: `{"ok":false,"error":"..."}`
//!
//! Callers must free every returned string using [`vial_free_string`].

use std::collections::{BTreeMap, HashMap};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;
use vial_core::{
    apply_vil_backup, decode_keycode_for_protocol, inspect_keyboard, keycode_catalog_full,
    list_vial_devices, load_sideload_json_file, load_vil_file, measure_macros,
    optimize_recorded_events, parse_keycode_for_protocol, qmk_settings_schema,
    save_vil_file_atomic, AltRepeatKeyEntry, ComboEntry, KeyOverrideEntry, KeyboardSnapshot,
    LightingState, LightingUpdate, MacroAction, MacroSaveResult, MockVialKeyboard,
    RealHidTransport, RecordedKeyEvent, RestoreSummary, TapDanceEntry, VialError, VialKeyboard,
};

/// Input byte caps enforced at the C ABI boundary before allocating or parsing.
const MAX_EXPR_BYTES: usize = 1024;
const MAX_PATH_BYTES: usize = 4096;
const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize)]
struct FfiResponse<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
struct SessionOpenResult {
    session_id: u64,
    read_only: bool,
    snapshot: KeyboardSnapshot,
}

#[derive(Serialize)]
struct LoadVilResult {
    summary: RestoreSummary,
    snapshot: KeyboardSnapshot,
}

enum Session {
    Mock(Box<VialKeyboard<MockVialKeyboard>>),
    Real(Box<VialKeyboard<RealHidTransport>>),
}

impl Session {
    fn snapshot(&self) -> &KeyboardSnapshot {
        match self {
            Session::Mock(kb) => kb.snapshot(),
            Session::Real(kb) => kb.snapshot(),
        }
    }

    fn set_keycode(
        &mut self,
        layer: u8,
        row: u8,
        col: u8,
        keycode: u16,
    ) -> Result<vial_core::KeycodeLabel, VialError> {
        match self {
            Session::Mock(kb) => kb.set_keycode(layer, row, col, keycode),
            Session::Real(kb) => kb.set_keycode(layer, row, col, keycode),
        }
    }

    fn set_encoder(
        &mut self,
        layer: u8,
        encoder_index: u8,
        dir: u8,
        keycode: u16,
    ) -> Result<vial_core::EncoderBinding, VialError> {
        match self {
            Session::Mock(kb) => kb.set_encoder(layer, encoder_index, dir, keycode),
            Session::Real(kb) => kb.set_encoder(layer, encoder_index, dir, keycode),
        }
    }

    fn set_read_only(&mut self, read_only: bool) {
        match self {
            Session::Mock(kb) => kb.set_read_only(read_only),
            Session::Real(kb) => kb.set_read_only(read_only),
        }
    }

    fn set_layout_option_values(&mut self, values: &[u32]) -> Result<u32, VialError> {
        match self {
            Session::Mock(kb) => kb.set_layout_option_values(values),
            Session::Real(kb) => kb.set_layout_option_values(values),
        }
    }

    fn set_layout_options(&mut self, value: u32) -> Result<u32, VialError> {
        match self {
            Session::Mock(kb) => kb.set_layout_options(value),
            Session::Real(kb) => kb.set_layout_options(value),
        }
    }

    fn unlock_start(&mut self) -> Result<vial_core::UnlockPollResult, VialError> {
        match self {
            Session::Mock(kb) => kb.unlock_start(),
            Session::Real(kb) => kb.unlock_start(),
        }
    }

    fn unlock_poll(&mut self) -> Result<vial_core::UnlockPollResult, VialError> {
        match self {
            Session::Mock(kb) => kb.unlock_poll(),
            Session::Real(kb) => kb.unlock_poll(),
        }
    }

    fn lock(&mut self) -> Result<(), VialError> {
        match self {
            Session::Mock(kb) => kb.lock(),
            Session::Real(kb) => kb.lock(),
        }
    }

    fn poll_matrix(&mut self) -> Result<Vec<Vec<bool>>, VialError> {
        match self {
            Session::Mock(kb) => kb.poll_matrix(),
            Session::Real(kb) => kb.poll_matrix(),
        }
    }

    fn reload_macros(&mut self) -> Result<MacroSaveResult, VialError> {
        match self {
            Session::Mock(kb) => kb.reload_macros(),
            Session::Real(kb) => kb.reload_macros(),
        }
    }

    fn set_macros(&mut self, macros: Vec<Vec<MacroAction>>) -> Result<MacroSaveResult, VialError> {
        match self {
            Session::Mock(kb) => kb.set_macros(macros),
            Session::Real(kb) => kb.set_macros(macros),
        }
    }

    fn set_tap_dance(&mut self, idx: u8, entry: TapDanceEntry) -> Result<TapDanceEntry, VialError> {
        match self {
            Session::Mock(kb) => kb.set_tap_dance(idx, entry),
            Session::Real(kb) => kb.set_tap_dance(idx, entry),
        }
    }

    fn set_combo(&mut self, idx: u8, entry: ComboEntry) -> Result<ComboEntry, VialError> {
        match self {
            Session::Mock(kb) => kb.set_combo(idx, entry),
            Session::Real(kb) => kb.set_combo(idx, entry),
        }
    }

    fn set_key_override(
        &mut self,
        idx: u8,
        entry: KeyOverrideEntry,
    ) -> Result<KeyOverrideEntry, VialError> {
        match self {
            Session::Mock(kb) => kb.set_key_override(idx, entry),
            Session::Real(kb) => kb.set_key_override(idx, entry),
        }
    }

    fn set_alt_repeat_key(
        &mut self,
        idx: u8,
        entry: AltRepeatKeyEntry,
    ) -> Result<AltRepeatKeyEntry, VialError> {
        match self {
            Session::Mock(kb) => kb.set_alt_repeat_key(idx, entry),
            Session::Real(kb) => kb.set_alt_repeat_key(idx, entry),
        }
    }

    fn set_lighting(&mut self, update: LightingUpdate) -> Result<LightingState, VialError> {
        match self {
            Session::Mock(kb) => kb.set_lighting(update),
            Session::Real(kb) => kb.set_lighting(update),
        }
    }

    fn save_lighting(&mut self) -> Result<(), VialError> {
        match self {
            Session::Mock(kb) => kb.save_lighting(),
            Session::Real(kb) => kb.save_lighting(),
        }
    }

    fn set_qmk_setting(&mut self, qsid: u16, value: u32) -> Result<u32, VialError> {
        match self {
            Session::Mock(kb) => kb.set_qmk_setting(qsid, value),
            Session::Real(kb) => kb.set_qmk_setting(qsid, value),
        }
    }

    fn reset_qmk_settings(&mut self) -> Result<BTreeMap<u16, u32>, VialError> {
        match self {
            Session::Mock(kb) => kb.reset_qmk_settings(),
            Session::Real(kb) => kb.reset_qmk_settings(),
        }
    }

    fn apply_vil_backup_parsed(
        &mut self,
        backup: &vial_core::VilBackup,
        ignore_uid: bool,
    ) -> Result<LoadVilResult, VialError> {
        let summary = match self {
            Session::Mock(kb) => apply_vil_backup(kb, backup, ignore_uid)?,
            Session::Real(kb) => apply_vil_backup(kb, backup, ignore_uid)?,
        };
        Ok(LoadVilResult {
            summary,
            snapshot: self.snapshot().clone(),
        })
    }
}

struct SessionRegistry {
    next_id: u64,
    close_all_epoch: u64,
    sessions: HashMap<u64, Arc<Mutex<Session>>>,
}

impl SessionRegistry {
    fn new() -> Self {
        Self {
            next_id: 1,
            close_all_epoch: 0,
            sessions: HashMap::new(),
        }
    }

    fn insert(&mut self, session: Session) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.sessions.insert(id, Arc::new(Mutex::new(session)));
        id
    }

    fn epoch(&self) -> u64 {
        self.close_all_epoch
    }
}

fn registry() -> &'static Mutex<SessionRegistry> {
    static REGISTRY: OnceLock<Mutex<SessionRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(SessionRegistry::new()))
}

fn current_close_epoch() -> u64 {
    registry().lock().unwrap_or_else(|e| e.into_inner()).epoch()
}

fn register_session_if_current(
    open_epoch: u64,
    session: Session,
) -> Result<(u64, bool, KeyboardSnapshot), VialError> {
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    if reg.epoch() != open_epoch {
        // A close-all ran while this device was opening; drop immediately to release its HID handle.
        drop(session);
        return Err(VialError::DeviceNotFound(
            "Session open cancelled because app is closing".into(),
        ));
    }
    let snapshot = session.snapshot().clone();
    let read_only = snapshot.read_only;
    let session_id = reg.insert(session);
    Ok((session_id, read_only, snapshot))
}

/// Runs `f` on one session while holding only that session's mutex (never the global registry).
fn with_session<T, F>(session_id: u64, f: F) -> Result<T, VialError>
where
    F: FnOnce(&mut Session) -> Result<T, VialError>,
{
    let handle = {
        let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        reg.sessions
            .get(&session_id)
            .cloned()
            .ok_or_else(|| VialError::DeviceNotFound(format!("Session {session_id} is not open")))?
    };

    let result = match handle.lock() {
        Ok(mut guard) => f(&mut guard),
        Err(_) => {
            // Remove only the poisoned session so its HID handle closes and other sessions keep working.
            let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
            reg.sessions.remove(&session_id);
            Err(VialError::Protocol(format!(
                "Session {session_id} encountered an unexpected error and was closed. Please reconnect."
            )))
        }
    };
    result
}

unsafe fn read_c_str(
    ptr: *const c_char,
    name: &str,
    max_bytes: usize,
) -> Result<String, VialError> {
    if ptr.is_null() {
        return Err(VialError::Protocol(format!("{name} pointer was null")));
    }
    let c_str = CStr::from_ptr(ptr);
    let bytes = c_str.to_bytes();
    if bytes.len() > max_bytes {
        return Err(VialError::Protocol(format!(
            "{name} exceeds safety limit ({} bytes, max {max_bytes})",
            bytes.len()
        )));
    }
    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| VialError::Protocol(format!("{name} was not valid UTF-8")))
}

fn ok_json<T: Serialize>(value: T) -> *mut c_char {
    let envelope = FfiResponse {
        ok: true,
        data: Some(value),
        error: None,
    };
    match serde_json::to_string(&envelope) {
        Ok(text) => to_c_string(text),
        Err(e) => err_json(format!("JSON serialization failed: {e}")),
    }
}

fn err_json(msg: impl Into<String>) -> *mut c_char {
    let envelope: FfiResponse<()> = FfiResponse {
        ok: false,
        data: None,
        error: Some(msg.into()),
    };
    let text = serde_json::to_string(&envelope)
        .unwrap_or_else(|_| r#"{"ok":false,"error":"Unknown error"}"#.to_string());
    to_c_string(text)
}

fn to_c_string(s: String) -> *mut c_char {
    // Strip any accidental interior NUL bytes so CString::new cannot panic.
    let safe = s.replace('\0', "");
    CString::new(safe)
        .expect("string with NUL removed is always valid CString")
        .into_raw()
}

fn guarded<F>(f: F) -> *mut c_char
where
    F: FnOnce() -> *mut c_char,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(ptr) => ptr,
        Err(_) => err_json("Unexpected panic inside vial_core"),
    }
}

/// Returns the `vial_core` library version wrapped in the standard JSON envelope.
#[no_mangle]
pub extern "C" fn vial_core_version() -> *mut c_char {
    guarded(|| ok_json(env!("CARGO_PKG_VERSION")))
}

/// Lists detected QMK/VIA/Vial raw-HID USB devices as JSON.
#[no_mangle]
pub extern "C" fn vial_list_devices_json() -> *mut c_char {
    guarded(|| match list_vial_devices() {
        Ok(devices) => ok_json(devices),
        Err(e) => err_json(e.to_string()),
    })
}

/// Inspects the built-in virtual Vial keyboard (safe offline demo) and returns JSON.
#[no_mangle]
pub extern "C" fn vial_inspect_mock_json() -> *mut c_char {
    guarded(|| {
        let mut mock = MockVialKeyboard::new();
        match inspect_keyboard(&mut mock) {
            Ok(snapshot) => ok_json(snapshot),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Opens a connected keyboard by OS device path (read-only) and returns its snapshot as JSON.
///
/// # Safety
/// `path` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_inspect_device_by_path_json(path: *const c_char) -> *mut c_char {
    guarded(|| {
        let path_str = match read_c_str(path, "Device path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let mut transport = match RealHidTransport::open_path(&path_str) {
            Ok(t) => t,
            Err(e) => return err_json(e.to_string()),
        };
        match inspect_keyboard(&mut transport) {
            Ok(snapshot) => ok_json(snapshot),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Opens a stateful session for the built-in virtual keyboard (editing enabled by default).
#[no_mangle]
pub extern "C" fn vial_open_mock_json() -> *mut c_char {
    guarded(|| {
        let open_epoch = current_close_epoch();
        let kb = match VialKeyboard::open(MockVialKeyboard::new()) {
            Ok(k) => k,
            Err(e) => return err_json(e.to_string()),
        };
        match register_session_if_current(open_epoch, Session::Mock(Box::new(kb))) {
            Ok((session_id, read_only, snapshot)) => ok_json(SessionOpenResult {
                session_id,
                read_only,
                snapshot,
            }),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Opens a stateful session for a real connected keyboard by OS device path.
/// Read-Only Safety is enabled by default inside Rust for real USB hardware.
///
/// # Safety
/// `path` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_open_device_json(path: *const c_char) -> *mut c_char {
    guarded(|| {
        let open_epoch = current_close_epoch();
        let path_str = match read_c_str(path, "Device path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let transport = match RealHidTransport::open_path(&path_str) {
            Ok(t) => t,
            Err(e) => return err_json(e.to_string()),
        };
        let mut kb = match VialKeyboard::open(transport) {
            Ok(k) => k,
            Err(e) => return err_json(e.to_string()),
        };
        kb.set_read_only(true);
        match register_session_if_current(open_epoch, Session::Real(Box::new(kb))) {
            Ok((session_id, read_only, snapshot)) => ok_json(SessionOpenResult {
                session_id,
                read_only,
                snapshot,
            }),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Opens a connected VIA keyboard using a local sideloaded `.json` definition file.
/// Read-Only Safety is enabled by default inside Rust for real USB hardware.
///
/// # Safety
/// Both pointers must be valid, null-terminated UTF-8 C strings or null.
#[no_mangle]
pub unsafe extern "C" fn vial_open_device_sideload_json(
    device_path: *const c_char,
    json_path: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let open_epoch = current_close_epoch();
        let path_str = match read_c_str(device_path, "Device path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let json_str = match read_c_str(json_path, "VIA JSON path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let def = match load_sideload_json_file(Path::new(&json_str)) {
            Ok(d) => d,
            Err(e) => return err_json(e.to_string()),
        };
        let transport = match RealHidTransport::open_path(&path_str) {
            Ok(t) => t,
            Err(e) => return err_json(e.to_string()),
        };
        let mut kb = match VialKeyboard::open_with_sideload(transport, def) {
            Ok(k) => k,
            Err(e) => return err_json(e.to_string()),
        };
        kb.set_read_only(true);
        match register_session_if_current(open_epoch, Session::Real(Box::new(kb))) {
            Ok((session_id, read_only, snapshot)) => ok_json(SessionOpenResult {
                session_id,
                read_only,
                snapshot,
            }),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Opens the virtual keyboard using a local sideloaded VIA `.json` layout file (safe offline test).
///
/// # Safety
/// `json_path` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_open_mock_sideload_json(json_path: *const c_char) -> *mut c_char {
    guarded(|| {
        let open_epoch = current_close_epoch();
        let json_str = match read_c_str(json_path, "VIA JSON path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let def = match load_sideload_json_file(Path::new(&json_str)) {
            Ok(d) => d,
            Err(e) => return err_json(e.to_string()),
        };
        let mock = match MockVialKeyboard::for_sideload_definition(&def) {
            Ok(m) => m,
            Err(e) => return err_json(e.to_string()),
        };
        let kb = match VialKeyboard::open_with_sideload(mock, def) {
            Ok(k) => k,
            Err(e) => return err_json(e.to_string()),
        };
        match register_session_if_current(open_epoch, Session::Mock(Box::new(kb))) {
            Ok((session_id, read_only, snapshot)) => ok_json(SessionOpenResult {
                session_id,
                read_only,
                snapshot,
            }),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Toggles Rust-side Read-Only Safety for an open session.
#[no_mangle]
pub extern "C" fn vial_session_set_read_only_json(session_id: u64, read_only: u8) -> *mut c_char {
    let flag = read_only != 0;
    guarded(|| {
        match with_session(session_id, |s| {
            s.set_read_only(flag);
            Ok(flag)
        }) {
            Ok(val) => ok_json(val),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Closes a single keyboard session and releases its HID handle.
#[no_mangle]
pub extern "C" fn vial_close_session_json(session_id: u64) -> *mut c_char {
    guarded(|| {
        let removed = {
            let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
            reg.sessions.remove(&session_id)
        };
        let existed = removed.is_some();
        drop(removed);
        ok_json(existed)
    })
}

/// Closes all open keyboard sessions (call on app exit to release all HID handles).
#[no_mangle]
pub extern "C" fn vial_close_all_sessions_json() -> *mut c_char {
    guarded(|| {
        let drained: Vec<Arc<Mutex<Session>>> = {
            let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
            reg.close_all_epoch = reg.close_all_epoch.saturating_add(1);
            reg.sessions.drain().map(|(_, s)| s).collect()
        };
        let count = drained.len();
        drop(drained);
        ok_json(count)
    })
}

/// Returns the latest cached snapshot for an open session.
#[no_mangle]
pub extern "C" fn vial_session_snapshot_json(session_id: u64) -> *mut c_char {
    guarded(
        || match with_session(session_id, |s| Ok(s.snapshot().clone())) {
            Ok(snapshot) => ok_json(snapshot),
            Err(e) => err_json(e.to_string()),
        },
    )
}

/// Writes a keycode at `(layer, row, col)` on an open session and returns its decoded label.
#[no_mangle]
pub extern "C" fn vial_session_set_keycode_json(
    session_id: u64,
    layer: u8,
    row: u8,
    col: u8,
    keycode: u16,
) -> *mut c_char {
    guarded(
        || match with_session(session_id, |s| s.set_keycode(layer, row, col, keycode)) {
            Ok(label) => ok_json(label),
            Err(e) => err_json(e.to_string()),
        },
    )
}

/// Writes one rotary encoder direction (`dir`: `0 = CCW`, `1 = CW`) on an open session.
#[no_mangle]
pub extern "C" fn vial_session_set_encoder_json(
    session_id: u64,
    layer: u8,
    encoder_index: u8,
    dir: u8,
    keycode: u16,
) -> *mut c_char {
    guarded(|| {
        match with_session(session_id, |s| {
            s.set_encoder(layer, encoder_index, dir, keycode)
        }) {
            Ok(binding) => ok_json(binding),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Writes selected physical layout option indices (packed in Rust) onto an open session.
///
/// # Safety
/// `values_json` must be a valid, null-terminated UTF-8 JSON array of unsigned integers or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_layout_option_values_json(
    session_id: u64,
    values_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(values_json, "Layout option values JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let values: Vec<u32> = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid layout option values JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_layout_option_values(&values)) {
            Ok(val) => ok_json(val),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Writes the packed physical layout options bitfield on an open session.
#[no_mangle]
pub extern "C" fn vial_session_set_layout_options_json(session_id: u64, value: u32) -> *mut c_char {
    guarded(
        || match with_session(session_id, |s| s.set_layout_options(value)) {
            Ok(val) => ok_json(val),
            Err(e) => err_json(e.to_string()),
        },
    )
}

/// Starts the Vial security unlock sequence and returns the initial poll result.
#[no_mangle]
pub extern "C" fn vial_session_unlock_start_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::unlock_start) {
        Ok(poll) => ok_json(poll),
        Err(e) => err_json(e.to_string()),
    })
}

/// Polls the Vial security unlock countdown on an open session.
#[no_mangle]
pub extern "C" fn vial_session_unlock_poll_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::unlock_poll) {
        Ok(poll) => ok_json(poll),
        Err(e) => err_json(e.to_string()),
    })
}

/// Re-locks the keyboard on an open session.
#[no_mangle]
pub extern "C" fn vial_session_lock_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::lock) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    })
}

/// Polls the live switch matrix state (`rows x cols` booleans) on an open session.
#[no_mangle]
pub extern "C" fn vial_session_poll_matrix_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::poll_matrix) {
        Ok(matrix) => ok_json(matrix),
        Err(e) => err_json(e.to_string()),
    })
}

/// Simulates pressing or releasing a key on a virtual (mock) keyboard session.
#[no_mangle]
pub extern "C" fn vial_session_mock_set_matrix_key_json(
    session_id: u64,
    row: u8,
    col: u8,
    pressed: u8,
) -> *mut c_char {
    guarded(|| {
        match with_session(session_id, |s| match s {
            Session::Mock(kb) => kb.transport_mut().set_matrix_key(row, col, pressed != 0),
            Session::Real(_) => Err(VialError::Unsupported(
                "Simulated matrix presses are only supported on the virtual keyboard".into(),
            )),
        }) {
            Ok(()) => ok_json(true),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Returns the categorized keycode catalog including `M0..` macros and `TD(0)..` tap dance keys.
#[no_mangle]
pub extern "C" fn vial_keycode_catalog_full_json(
    layer_count: u8,
    macro_count: u8,
    tap_dance_count: u8,
    vial_protocol: u32,
) -> *mut c_char {
    guarded(|| {
        ok_json(keycode_catalog_full(
            layer_count,
            macro_count,
            tap_dance_count,
            vial_protocol,
        ))
    })
}

/// Parses a QMK/Vial keycode string using the connected keyboard's Vial protocol version.
///
/// # Safety
/// `expr` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_parse_keycode_for_protocol_json(
    expr: *const c_char,
    vial_protocol: u32,
) -> *mut c_char {
    guarded(|| {
        let text = match read_c_str(expr, "Keycode expression", MAX_EXPR_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        match parse_keycode_for_protocol(&text, vial_protocol) {
            Ok(code) => ok_json(decode_keycode_for_protocol(code, vial_protocol)),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Measures macro EEPROM usage without locking any keyboard session (safe to call from UI).
///
/// # Safety
/// `macros_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_measure_macros_json(
    macro_count: u8,
    macro_memory: u16,
    macro_protocol: u32,
    macros_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(macros_json, "Macros JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let macros: Vec<Vec<MacroAction>> = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(e) => return err_json(format!("Invalid macros JSON: {e}")),
        };
        match measure_macros(
            &macros,
            usize::from(macro_count),
            usize::from(macro_memory),
            macro_protocol,
        ) {
            Ok(report) => ok_json(report),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Saves draft macros onto an open unlocked keyboard session.
///
/// # Safety
/// `macros_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_macros_json(
    session_id: u64,
    macros_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(macros_json, "Macros JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let macros: Vec<Vec<MacroAction>> = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(e) => return err_json(format!("Invalid macros JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_macros(macros)) {
            Ok(result) => ok_json(result),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Reloads only the macro buffer from an open keyboard session.
#[no_mangle]
pub extern "C" fn vial_session_reload_macros_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::reload_macros) {
        Ok(result) => ok_json(result),
        Err(e) => err_json(e.to_string()),
    })
}

/// Optimizes recorded macro events without locking any keyboard session.
///
/// # Safety
/// `events_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_optimize_macro_events_json(
    keycode_protocol: u32,
    macro_protocol: u32,
    events_json: *const c_char,
    include_delays: u8,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(events_json, "Recorded events JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let events: Vec<RecordedKeyEvent> = match serde_json::from_str(&raw) {
            Ok(ev) => ev,
            Err(e) => return err_json(format!("Invalid recorded events JSON: {e}")),
        };
        let allow_delays = include_delays != 0 && macro_protocol >= 2;
        ok_json(optimize_recorded_events(
            &events,
            allow_delays,
            keycode_protocol,
        ))
    })
}

/// Writes one Tap Dance entry on an open session.
///
/// # Safety
/// `entry_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_tap_dance_json(
    session_id: u64,
    idx: u8,
    entry_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(entry_json, "Tap Dance JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let entry: TapDanceEntry = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid Tap Dance JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_tap_dance(idx, entry)) {
            Ok(saved) => ok_json(saved),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Writes one Combo entry on an open session.
///
/// # Safety
/// `entry_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_combo_json(
    session_id: u64,
    idx: u8,
    entry_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(entry_json, "Combo JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let entry: ComboEntry = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid Combo JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_combo(idx, entry)) {
            Ok(saved) => ok_json(saved),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Writes one Key Override entry on an open session.
///
/// # Safety
/// `entry_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_key_override_json(
    session_id: u64,
    idx: u8,
    entry_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(entry_json, "Key Override JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let entry: KeyOverrideEntry = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid Key Override JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_key_override(idx, entry)) {
            Ok(saved) => ok_json(saved),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Writes one Alt Repeat Key entry on an open session.
///
/// # Safety
/// `entry_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_alt_repeat_key_json(
    session_id: u64,
    idx: u8,
    entry_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(entry_json, "Alt Repeat Key JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let entry: AltRepeatKeyEntry = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid Alt Repeat Key JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_alt_repeat_key(idx, entry)) {
            Ok(saved) => ok_json(saved),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Applies one live lighting update on an open session and returns the updated lighting state.
///
/// # Safety
/// `update_json` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_set_lighting_json(
    session_id: u64,
    update_json: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let raw = match read_c_str(update_json, "Lighting update JSON", MAX_JSON_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let update: LightingUpdate = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid lighting update JSON: {e}")),
        };
        match with_session(session_id, |s| s.set_lighting(update)) {
            Ok(state) => ok_json(state),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Persists current lighting settings to keyboard EEPROM.
#[no_mangle]
pub extern "C" fn vial_session_save_lighting_json(session_id: u64) -> *mut c_char {
    guarded(|| match with_session(session_id, Session::save_lighting) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    })
}

/// Returns the bundled QMK Settings UI schema (7 tabs, QSIDs 1..=27).
#[no_mangle]
pub extern "C" fn vial_qmk_settings_schema_json() -> *mut c_char {
    guarded(|| ok_json(qmk_settings_schema()))
}

/// Writes one QMK Setting value (`qsid`) on an open session.
#[no_mangle]
pub extern "C" fn vial_session_set_qmk_setting_json(
    session_id: u64,
    qsid: u16,
    value: u32,
) -> *mut c_char {
    guarded(
        || match with_session(session_id, |s| s.set_qmk_setting(qsid, value)) {
            Ok(saved) => ok_json(saved),
            Err(e) => err_json(e.to_string()),
        },
    )
}

/// Resets all QMK Settings to firmware defaults and returns the reloaded map.
#[no_mangle]
pub extern "C" fn vial_session_reset_qmk_settings_json(session_id: u64) -> *mut c_char {
    guarded(
        || match with_session(session_id, Session::reset_qmk_settings) {
            Ok(values) => ok_json(values),
            Err(e) => err_json(e.to_string()),
        },
    )
}

/// Saves the current session's keymap to a `.vil` file using safe atomic replacement.
/// Clones the snapshot quickly and performs disk I/O outside the session lock.
///
/// # Safety
/// `file_path` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_save_vil_json(
    session_id: u64,
    file_path: *const c_char,
) -> *mut c_char {
    guarded(|| {
        let path_str = match read_c_str(file_path, "File path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let snapshot = match with_session(session_id, |s| Ok(s.snapshot().clone())) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        match save_vil_file_atomic(&snapshot, Path::new(&path_str)) {
            Ok(()) => ok_json(true),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Loads a `.vil` backup file and applies changed entries to an open keyboard session.
/// Reads and parses the file from disk outside the session lock.
///
/// # Safety
/// `file_path` must be a valid, null-terminated UTF-8 C string or null.
#[no_mangle]
pub unsafe extern "C" fn vial_session_load_vil_json(
    session_id: u64,
    file_path: *const c_char,
    ignore_uid: u8,
) -> *mut c_char {
    guarded(|| {
        let path_str = match read_c_str(file_path, "File path", MAX_PATH_BYTES) {
            Ok(s) => s,
            Err(e) => return err_json(e.to_string()),
        };
        let backup = match load_vil_file(Path::new(&path_str)) {
            Ok(b) => b,
            Err(e) => return err_json(e.to_string()),
        };
        match with_session(session_id, |s| {
            s.apply_vil_backup_parsed(&backup, ignore_uid != 0)
        }) {
            Ok(result) => ok_json(result),
            Err(e) => err_json(e.to_string()),
        }
    })
}

/// Frees a UTF-8 string previously returned by any `vial_*` function.
///
/// Passing a null pointer is safe and does nothing.
///
/// # Safety
/// `ptr` must be null or a pointer returned by a `vial_*` function that has not yet been freed.
#[no_mangle]
pub unsafe extern "C" fn vial_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take_json(ptr: *mut c_char) -> serde_json::Value {
        assert!(!ptr.is_null());
        let text = unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .expect("valid UTF-8")
            .to_string();
        unsafe { vial_free_string(ptr) };
        serde_json::from_str(&text).expect("valid JSON")
    }

    #[test]
    fn mock_ffi_returns_ok_json_and_frees_cleanly() {
        let value = take_json(vial_inspect_mock_json());
        assert_eq!(value["ok"], true);
        assert_eq!(value["data"]["name"], "Vessil Virtual 4x5");
        assert_eq!(value["data"]["layers"], 2);
    }

    #[test]
    fn session_edit_unlock_matrix_backup_and_close_flow() {
        let open = take_json(vial_open_mock_json());
        assert_eq!(open["ok"], true);
        let sid = open["data"]["session_id"].as_u64().expect("session_id");

        // Keycode catalog + Any parser
        let catalog = take_json(vial_keycode_catalog_full_json(4, 0, 0, 6));
        assert_eq!(catalog["ok"], true);
        assert_eq!(catalog["data"].as_array().unwrap().len(), 6);

        let expr = CString::new("LCTL(KC_C)").unwrap();
        let parsed = take_json(unsafe { vial_parse_keycode_for_protocol_json(expr.as_ptr(), 6) });
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["data"]["code"], 0x0106);

        // Read-Only safety gate enforced inside Rust
        assert_eq!(
            take_json(vial_session_set_read_only_json(sid, 1))["data"],
            true
        );
        assert_eq!(
            take_json(vial_session_set_keycode_json(sid, 0, 1, 0, 0x0004))["ok"],
            false
        );
        assert_eq!(
            take_json(vial_session_set_read_only_json(sid, 0))["data"],
            false
        );

        // Oversized keycode expression rejected at FFI boundary
        let huge = CString::new("A".repeat(MAX_EXPR_BYTES + 10)).unwrap();
        assert_eq!(
            take_json(unsafe { vial_parse_keycode_for_protocol_json(huge.as_ptr(), 6) })["ok"],
            false
        );

        // Edit keycode, encoder, and layout options
        let set_kc = take_json(vial_session_set_keycode_json(sid, 0, 1, 0, 0x0004));
        assert_eq!(set_kc["ok"], true);
        assert_eq!(set_kc["data"]["qmk_id"], "KC_A");

        let set_enc = take_json(vial_session_set_encoder_json(sid, 0, 0, 1, 0x00A8));
        assert_eq!(set_enc["ok"], true);
        assert_eq!(set_enc["data"]["clockwise"]["qmk_id"], "KC_MUTE");

        let set_opt = take_json(vial_session_set_layout_options_json(sid, 1));
        assert_eq!(set_opt["ok"], true);
        assert_eq!(set_opt["data"], 1);

        // Unlock sequence + simulated matrix press + poll + lock
        let mock_press = take_json(vial_session_mock_set_matrix_key_json(sid, 0, 2, 1));
        assert_eq!(mock_press["ok"], true);

        let locked_mat = take_json(vial_session_poll_matrix_json(sid));
        assert_eq!(locked_mat["data"][0][2], false);

        let start = take_json(vial_session_unlock_start_json(sid));
        assert_eq!(start["ok"], true);
        let mut unlocked = start["data"]["unlocked"].as_bool().unwrap_or(false);
        for _ in 0..20 {
            let poll = take_json(vial_session_unlock_poll_json(sid));
            if poll["data"]["unlocked"] == true {
                unlocked = true;
                break;
            }
        }
        assert!(unlocked);

        let open_mat = take_json(vial_session_poll_matrix_json(sid));
        assert_eq!(open_mat["data"][0][2], true);

        let locked = take_json(vial_session_lock_json(sid));
        assert_eq!(locked["ok"], true);

        // Save .vil and restore onto a second mock session
        let tmp_path =
            std::env::temp_dir().join(format!("vial_ffi_test_{}.vil", std::process::id()));
        let c_path = CString::new(tmp_path.to_str().unwrap()).unwrap();
        let saved = take_json(unsafe { vial_session_save_vil_json(sid, c_path.as_ptr()) });
        assert_eq!(saved["ok"], true);

        let open2 = take_json(vial_open_mock_json());
        let sid2 = open2["data"]["session_id"].as_u64().expect("session_id 2");
        let loaded = take_json(unsafe { vial_session_load_vil_json(sid2, c_path.as_ptr(), 0) });
        let _ = std::fs::remove_file(&tmp_path);
        assert_eq!(loaded["ok"], true);
        assert_eq!(loaded["data"]["summary"]["keys_updated"], 1);
        assert_eq!(loaded["data"]["summary"]["encoders_updated"], 1);
        assert_eq!(
            loaded["data"]["snapshot"]["keymap"][0][1][0]["qmk_id"],
            "KC_A"
        );

        // Close sessions
        assert_eq!(take_json(vial_close_session_json(sid))["data"], true);
        assert_eq!(take_json(vial_close_session_json(sid2))["data"], true);
        assert_eq!(take_json(vial_session_snapshot_json(sid))["ok"], false);
    }

    #[test]
    fn free_null_is_safe() {
        unsafe { vial_free_string(std::ptr::null_mut()) };
    }

    #[test]
    fn macro_ffi_endpoints_cover_catalog_measure_save_reload_and_optimizer() {
        let open = take_json(vial_open_mock_json());
        assert_eq!(open["ok"], true);
        let sid = open["data"]["session_id"].as_u64().expect("session_id");

        // Protocol-aware catalog includes Macros category
        let cat = take_json(vial_keycode_catalog_full_json(2, 8, 0, 6));
        assert_eq!(cat["ok"], true);
        assert_eq!(cat["data"].as_array().unwrap().len(), 7);

        // Protocol-aware parse supports M0 on v5 vs v6
        let m0 = CString::new("M0").unwrap();
        let parsed_v6 = take_json(unsafe { vial_parse_keycode_for_protocol_json(m0.as_ptr(), 6) });
        assert_eq!(parsed_v6["data"]["code"], 0x7700);
        let parsed_v5 = take_json(unsafe { vial_parse_keycode_for_protocol_json(m0.as_ptr(), 5) });
        assert_eq!(parsed_v5["data"]["code"], 0x5F12);

        // Draft macros (8 slots matching mock)
        let mut macros = open["data"]["snapshot"]["macros"]
            .as_array()
            .unwrap()
            .clone();
        macros[3] = serde_json::json!([
            { "type": "text", "text": "hello" },
            { "type": "delay", "ms": 100 }
        ]);
        let macros_c = CString::new(serde_json::to_string(&macros).unwrap()).unwrap();

        let measured = take_json(unsafe { vial_measure_macros_json(8, 512, 6, macros_c.as_ptr()) });
        assert_eq!(measured["ok"], true);
        assert_eq!(measured["data"]["fits"], true);

        // Writing while locked fails cleanly
        let locked_err = take_json(unsafe { vial_session_set_macros_json(sid, macros_c.as_ptr()) });
        assert_eq!(locked_err["ok"], false);

        // Unlock, save, and reload
        take_json(vial_session_unlock_start_json(sid));
        for _ in 0..20 {
            let poll = take_json(vial_session_unlock_poll_json(sid));
            if poll["data"]["unlocked"] == true {
                break;
            }
        }
        let saved = take_json(unsafe { vial_session_set_macros_json(sid, macros_c.as_ptr()) });
        assert_eq!(saved["ok"], true);
        assert_eq!(saved["data"]["used_bytes"], measured["data"]["used_bytes"]);

        let reloaded = take_json(vial_session_reload_macros_json(sid));
        assert_eq!(reloaded["ok"], true);
        assert_eq!(reloaded["data"]["macros"][3][0]["text"], "hello");

        // Optimizer endpoint
        let events_c = CString::new(
            serde_json::json!([
                { "keycode": 0x0004, "is_down": true },
                { "keycode": 0x0004, "is_down": false },
                { "keycode": 0x0005, "is_down": true },
                { "keycode": 0x0005, "is_down": false }
            ])
            .to_string(),
        )
        .unwrap();
        let opt = take_json(unsafe { vial_optimize_macro_events_json(6, 6, events_c.as_ptr(), 0) });
        assert_eq!(opt["ok"], true);
        assert_eq!(opt["data"][0]["type"], "text");
        assert_eq!(opt["data"][0]["text"], "ab");

        take_json(vial_close_session_json(sid));
    }

    #[test]
    fn mock_sideload_loads_temp_via_json_and_skips_vial_only_features() {
        let tmp_path =
            std::env::temp_dir().join(format!("vial_sideload_test_{}.json", std::process::id()));
        let sample = serde_json::json!({
            "name": "Sideloaded Test 2x3",
            "matrix": { "rows": 2, "cols": 3 },
            "layouts": {
                "keymap": [
                    ["0,0", "0,1", "0,2"],
                    ["1,0", "1,1", "1,2"]
                ]
            }
        });
        std::fs::write(&tmp_path, serde_json::to_string(&sample).unwrap()).unwrap();
        let c_path = CString::new(tmp_path.to_str().unwrap()).unwrap();
        let opened = take_json(unsafe { vial_open_mock_sideload_json(c_path.as_ptr()) });
        let _ = std::fs::remove_file(&tmp_path);

        assert_eq!(opened["ok"], true);
        assert_eq!(opened["data"]["snapshot"]["name"], "Sideloaded Test 2x3");
        assert_eq!(opened["data"]["snapshot"]["is_sideloaded"], true);
        assert_eq!(opened["data"]["snapshot"]["unlocked"], true);
        assert_eq!(opened["data"]["snapshot"]["tap_dance_count"], 0);
        let sid = opened["data"]["session_id"].as_u64().unwrap();
        take_json(vial_close_session_json(sid));
    }
}
