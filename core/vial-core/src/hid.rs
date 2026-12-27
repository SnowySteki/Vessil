use std::ffi::CString;
use std::time::Duration;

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
    const READ_TIMEOUT_MS: i32 = 500;
    const MAX_RETRIES: usize = 10;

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
}

impl HidTransport for RealHidTransport {
    fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError> {
        // On Windows (and hidapi in general), byte 0 is the report ID (0x00).
        let mut out_buf = [0u8; MSG_LEN + 1];
        out_buf[1..].copy_from_slice(packet);

        let mut read_buf = [0u8; MSG_LEN + 1];

        for attempt in 0..Self::MAX_RETRIES {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(200));
            }

            let written = match self.device.write(&out_buf) {
                Ok(n) => n,
                Err(_) => continue,
            };
            if written != MSG_LEN + 1 {
                continue;
            }

            let read_len = match self
                .device
                .read_timeout(&mut read_buf, Self::READ_TIMEOUT_MS)
            {
                Ok(n) => n,
                Err(_) => continue,
            };
            if read_len == 0 {
                continue;
            }

            let mut reply = [0u8; MSG_LEN];
            if read_len == MSG_LEN + 1 {
                // Skip leading report ID byte if the OS returned it.
                reply.copy_from_slice(&read_buf[1..MSG_LEN + 1]);
            } else {
                let copy_len = read_len.min(MSG_LEN);
                reply[..copy_len].copy_from_slice(&read_buf[..copy_len]);
            }
            return Ok(reply);
        }

        Err(VialError::Timeout {
            attempts: Self::MAX_RETRIES,
        })
    }
}
