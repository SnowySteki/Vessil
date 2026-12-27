//! Thin C-ABI bridge (`vial_core.dll` / `libvial_core.dylib`) for WinUI 3 and future AppKit UIs.
//!
//! Every exported function catches Rust panics and returns a heap-allocated UTF-8 JSON string:
//! - On success: `{"ok":true,"data":...}`
//! - On failure: `{"ok":false,"error":"..."}`
//!
//! Callers must free every returned string using [`vial_free_string`].

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde::Serialize;
use vial_core::{inspect_keyboard, list_vial_devices, MockVialKeyboard, RealHidTransport};

#[derive(Serialize)]
struct FfiResponse<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(value: T) -> *mut c_char {
    let envelope = FfiResponse {
        ok: true,
        data: Some(value),
        error: None,
    };
    let text = serde_json::to_string(&envelope)
        .unwrap_or_else(|e| format!(r#"{{"ok":false,"error":"JSON serialization failed: {e}"}}"#));
    to_c_string(text)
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
        if path.is_null() {
            return err_json("Device path pointer was null");
        }
        let path_str = match CStr::from_ptr(path).to_str() {
            Ok(s) => s,
            Err(_) => return err_json("Device path was not valid UTF-8"),
        };
        let mut transport = match RealHidTransport::open_path(path_str) {
            Ok(t) => t,
            Err(e) => return err_json(e.to_string()),
        };
        match inspect_keyboard(&mut transport) {
            Ok(snapshot) => ok_json(snapshot),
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

    #[test]
    fn mock_ffi_returns_ok_json_and_frees_cleanly() {
        let ptr = vial_inspect_mock_json();
        assert!(!ptr.is_null());

        let text = unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .expect("valid UTF-8")
            .to_string();
        unsafe { vial_free_string(ptr) };

        let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(value["ok"], true);
        assert_eq!(value["data"]["name"], "Vial-NewUI Virtual 4x5");
        assert_eq!(value["data"]["layers"], 2);
    }

    #[test]
    fn free_null_is_safe() {
        unsafe { vial_free_string(std::ptr::null_mut()) };
    }
}
