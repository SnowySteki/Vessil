//! Shared Rust core for Vial-NewUI.
//!
//! Designed to power both the Windows WinUI 3 interface and a future macOS AppKit interface
//! through `vial-ffi`.

pub mod backup;
pub mod error;
pub mod hid;
pub mod keyboard;
pub mod keycodes;
pub mod kle;
pub mod macros;
pub mod mock;
pub mod protocol;
pub mod transport;

pub use backup::{
    apply_vil_backup, export_vil_to_string, load_vil_file, save_vil_file_atomic, RestoreSummary,
    VilBackup,
};
pub use error::VialError;
pub use hid::{list_vial_devices, DeviceInfo, RealHidTransport};
pub use keyboard::{
    inspect_keyboard, EncoderBinding, KeyboardSnapshot, LayoutOption, VialKeyboard,
};
pub use keycodes::{
    basic_keycode_printable_char, decode_keycode, decode_keycode_for_protocol, keycode_catalog,
    keycode_catalog_for_keyboard, parse_keycode, parse_keycode_for_protocol, KeycodeCategory,
    KeycodeEntry, KeycodeLabel, QK_MACRO_V5, QK_MACRO_V6,
};
pub use kle::KeyGeometry;
pub use macros::{
    deserialize_macro, deserialize_macros, macros_to_vil_values, measure_macros,
    normalize_macros_labels, optimize_recorded_events, serialize_macro, serialize_macros,
    vil_values_to_macros, MacroAction, MacroMeasureResult, MacroSaveResult, RecordedKeyEvent,
    MAX_MACRO_DELAY_MS, PROTOCOL_MAX_MACRO_DELAY_MS,
};
pub use mock::MockVialKeyboard;
pub use protocol::UnlockPollResult;
pub use transport::HidTransport;
