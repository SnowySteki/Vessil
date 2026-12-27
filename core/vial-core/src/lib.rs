//! Shared Rust core for Vial-NewUI (read-only Step 2A prototype).
//!
//! Designed to power both the Windows WinUI 3 interface and a future macOS AppKit interface
//! through `vial-ffi`.

pub mod error;
pub mod hid;
pub mod keyboard;
pub mod keycodes;
pub mod kle;
pub mod mock;
pub mod protocol;
pub mod transport;

pub use error::VialError;
pub use hid::{list_vial_devices, DeviceInfo, RealHidTransport};
pub use keyboard::{inspect_keyboard, EncoderBinding, KeyboardSnapshot, LayoutOption};
pub use keycodes::{decode_keycode, KeycodeLabel};
pub use kle::KeyGeometry;
pub use mock::MockVialKeyboard;
pub use transport::HidTransport;
