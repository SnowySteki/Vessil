//! Shared Rust core for Vessil.
//!
//! Designed to power both the Windows WinUI 3 interface and a future macOS AppKit interface
//! through `vial-ffi`.

pub mod backup;
pub mod dynamic;
pub mod error;
pub mod hid;
pub mod keyboard;
pub mod keycodes;
pub mod kle;
pub mod lighting;
pub mod macros;
pub mod mock;
pub mod protocol;
pub mod qmk_settings;
pub mod transport;

pub use backup::{
    apply_vil_backup, export_vil_to_string, load_vil_file, save_vil_file_atomic, RestoreSummary,
    VilBackup,
};
pub use dynamic::{
    is_bootloader_keycode, parse_dynamic_counts, AltRepeatKeyEntry, ComboEntry, DynamicCounts,
    KeyOverrideEntry, TapDanceEntry, AREP_OPT_BIDIRECTIONAL, AREP_OPT_DEFAULT_TO_THIS_ALT_KEY,
    AREP_OPT_ENABLED, AREP_OPT_IGNORE_MOD_HANDEDNESS, KO_OPT_ACTIVATION_NEGATIVE_MOD_UP,
    KO_OPT_ACTIVATION_REQUIRED_MOD_DOWN, KO_OPT_ACTIVATION_TRIGGER_DOWN, KO_OPT_ENABLED,
    KO_OPT_NO_REREGISTER_TRIGGER, KO_OPT_NO_UNREGISTER_ON_OTHER_KEY_DOWN, KO_OPT_ONE_MOD,
};
pub use error::VialError;
pub use hid::{list_vial_devices, DeviceInfo, RealHidTransport};
pub use keyboard::{
    decode_layout_options, effective_keycode_protocol, effective_macro_protocol,
    encode_layout_options, inspect_keyboard, inspect_keyboard_with_sideload,
    load_sideload_json_file, parse_uid_hex, EncoderBinding, KeyboardSnapshot, LayoutOption,
    VialKeyboard,
};
pub use keycodes::{
    basic_keycode_printable_char, decode_keycode, decode_keycode_for_protocol, keycode_catalog,
    keycode_catalog_for_keyboard, keycode_catalog_full, parse_keycode, parse_keycode_for_protocol,
    KeycodeCategory, KeycodeEntry, KeycodeLabel, QK_MACRO_V5, QK_MACRO_V6, QK_TAP_DANCE,
};
pub use kle::KeyGeometry;
pub use lighting::{
    qmk_rgblight_effects, vialrgb_effects_from_ids, BacklightState, LightingEffectInfo,
    LightingState, LightingUpdate, RgblightState, VialRgbState,
};
pub use macros::{
    deserialize_macro, deserialize_macros, macros_to_vil_values, measure_macros,
    normalize_macros_labels, optimize_recorded_events, serialize_macro, serialize_macros,
    vil_values_to_macros, MacroAction, MacroMeasureResult, MacroSaveResult, RecordedKeyEvent,
    MAX_MACRO_DELAY_MS, PROTOCOL_MAX_MACRO_DELAY_MS,
};
pub use mock::MockVialKeyboard;
pub use protocol::UnlockPollResult;
pub use qmk_settings::{
    decode_qsid_value, encode_qsid_value, qmk_settings_schema, qsid_width, QmkSettingsField,
    QmkSettingsTab,
};
pub use transport::HidTransport;
