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
    decode_keycode, keycode_catalog, parse_keycode, KeycodeCategory, KeycodeEntry, KeycodeLabel,
};
pub use kle::KeyGeometry;
pub use mock::MockVialKeyboard;
pub use protocol::UnlockPollResult;
pub use transport::HidTransport;
