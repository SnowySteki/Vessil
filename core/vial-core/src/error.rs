use thiserror::Error;

/// Errors returned by `vial-core` operations.
#[derive(Debug, Error)]
pub enum VialError {
    #[error("USB HID error: {0}")]
    Hid(String),

    #[error("No response from keyboard after {attempts} attempts")]
    Timeout { attempts: usize },

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Keyboard definition is too large ({actual} bytes, limit is {limit} bytes)")]
    DefinitionTooLarge { actual: usize, limit: usize },

    #[error("Could not decompress keyboard definition: {0}")]
    Decompression(String),

    #[error("Invalid keyboard definition JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid keyboard layout data: {0}")]
    InvalidLayout(String),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("File I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid keycode: {0}")]
    InvalidKeycode(String),

    #[error("Invalid .vil backup file: {0}")]
    InvalidBackup(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(String),
}
