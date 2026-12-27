use std::ffi::CString;

use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};

use crate::error::VialError;
use crate::protocol::{
    MSG_LEN, RAW_HID_USAGE, RAW_HID_USAGE_PAGE, VIAL_SERIAL_NUMBER_MAGIC, VIBL_SERIAL_NUMBER_MAGIC,
};
use crate::transport::HidTransport;

/// Summary of a detected QMK/VIA/Vial raw-HID USB device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceInfo {
    pub index: usize,
    pub vid: u16,
    pub pid: u16,
    pub manufacturer: String,
    pub product: String,
    pub serial_number: String,
    pub path: String,
    pub is_vial: bool,
    pub is_bootloader: bool,
}

/// Lists connected raw-HID devices (`usage_page == 0xFF60`, `usage == 0x61`).
///
/// Devices whose serial number contains `vial:f64c2b3c` are marked `is_vial = true`.
/// Non-Vial raw-HID keyboards (for example VIA-only boards) are still listed with
/// `is_vial = false` so users can easily see what Windows detected.
pub fn list_vial_devices() -> Result<Vec<DeviceInfo>, VialError> {
    let api = HidApi::new().map_err(|e| VialError::Hid(e.to_string()))?;
    let mut devices = Vec::new();

    for info in api.device_list() {
        let is_raw_hid = info.usage_page() == RAW_HID_USAGE_PAGE && info.usage() == RAW_HID_USAGE;
        let serial = info.serial_number().unwrap_or_default().to_string();
        let is_vial = serial.contains(VIAL_SERIAL_NUMBER_MAGIC);
        let is_bootloader = serial.contains(VIBL_SERIAL_NUMBER_MAGIC);

        if !is_raw_hid && !is_bootloader {
            continue;
        }

        let path = info.path().to_string_lossy().into_owned();
        let manufacturer = info.manufacturer_string().unwrap_or_default().to_string();
        let product = info.product_string().unwrap_or_default().to_string();

        devices.push(DeviceInfo {
            index: devices.len(),
            vid: info.vendor_id(),
            pid: info.product_id(),
            manufacturer,
            product,
            serial_number: serial,
            path,
            is_vial,
            is_bootloader,
        });
    }

    Ok(devices)
}

/// Real USB raw-HID transport backed by `hidapi`.
///
/// The handle is automatically closed when this struct is dropped.
pub struct RealHidTransport {
    device: HidDevice,
}

impl RealHidTransport {
    const READ_TIMEOUT_MS: i32 = 1000;
    const MAX_DRAIN_READS: usize = 4;
    const MAX_WRITE_WAIT_READS: usize = 2;

    /// Opens a keyboard by its OS device path (from [`list_vial_devices`]).
    pub fn open_path(path: &str) -> Result<Self, VialError> {
        let api = HidApi::new().map_err(|e| VialError::Hid(e.to_string()))?;
        let c_path = CString::new(path)
            .map_err(|_| VialError::DeviceNotFound("Device path contains a null byte".into()))?;
        let device = api
            .open_path(&c_path)
            .map_err(|e| VialError::Hid(format!("Could not open device: {e}")))?;
        Ok(Self { device })
    }

    /// Discards any stale unread HID IN packets queued from an earlier slow response.
    fn drain_stale_reports(&mut self) {
        let mut drain_buf = [0u8; MSG_LEN + 1];
        for _ in 0..Self::MAX_DRAIN_READS {
            match self.device.read_timeout(&mut drain_buf, 0) {
                Ok(n) if n > 0 => continue,
                _ => break,
            }
        }
    }
}

impl HidTransport for RealHidTransport {
    fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError> {
        // Clear stale replies before sending so a late packet from a previous command cannot
        // shift all future replies out of order.
        self.drain_stale_reports();

        // On Windows (and hidapi in general), byte 0 is the report ID (0x00).
        let mut out_buf = [0u8; MSG_LEN + 1];
        out_buf[1..].copy_from_slice(packet);

        let written = self
            .device
            .write(&out_buf)
            .map_err(|e| VialError::Hid(format!("USB write failed: {e}")))?;
        if written != MSG_LEN && written != MSG_LEN + 1 {
            return Err(VialError::Hid(format!(
                "Incomplete USB write: sent {written} bytes (expected {MSG_LEN} or {})",
                MSG_LEN + 1
            )));
        }

        // Wait for the reply without re-writing the command (re-writing non-idempotent commands
        // like EEPROM saves or unlock polls can run them twice or desync replies).
        let mut read_buf = [0u8; MSG_LEN + 1];
        for _ in 0..Self::MAX_WRITE_WAIT_READS {
            let read_len = self
                .device
                .read_timeout(&mut read_buf, Self::READ_TIMEOUT_MS)
                .map_err(|e| VialError::Hid(format!("USB read failed: {e}")))?;
            if read_len == 0 {
                continue;
            }
            if read_len < MSG_LEN {
                return Err(VialError::Hid(format!(
                    "Short USB read: received {read_len} bytes (expected at least {MSG_LEN})"
                )));
            }

            let mut reply = [0u8; MSG_LEN];
            if read_len == MSG_LEN + 1 {
                // Skip leading report ID byte if the OS returned it.
                reply.copy_from_slice(&read_buf[1..MSG_LEN + 1]);
            } else {
                reply.copy_from_slice(&read_buf[..MSG_LEN]);
            }
            return Ok(reply);
        }

        Err(VialError::Timeout {
            attempts: Self::MAX_WRITE_WAIT_READS,
        })
    }
}
