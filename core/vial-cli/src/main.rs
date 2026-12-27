//! Read-only command-line tester for `vial-core`.
//!
//! Safe to run on real Vial keyboards — sends zero write commands.

use std::env;
use std::process::ExitCode;

use vial_core::{
    inspect_keyboard, list_vial_devices, KeyboardSnapshot, MockVialKeyboard, RealHidTransport,
};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    let result = match args.as_slice() {
        [cmd] if cmd == "list" => cmd_list(),
        [cmd, flag] if cmd == "inspect" && flag == "--mock" => cmd_inspect_mock(),
        [cmd, flag, idx_text] if cmd == "inspect" && flag == "--device" => {
            cmd_inspect_device(idx_text)
        }
        [cmd] if cmd == "help" || cmd == "--help" || cmd == "-h" => {
            print_usage();
            Ok(())
        }
        _ => {
            print_usage();
            Err("Please pass a valid command.".to_string())
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("Error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    println!("vial-cli — safe, read-only Vial keyboard tester");
    println!();
    println!("Usage:");
    println!("  cargo run -p vial-cli -- list");
    println!("  cargo run -p vial-cli -- inspect --mock");
    println!("  cargo run -p vial-cli -- inspect --device <index>");
}

fn cmd_list() -> Result<(), String> {
    let devices = list_vial_devices().map_err(|e| e.to_string())?;
    if devices.is_empty() {
        println!("No VIA/Vial raw-HID keyboards detected.");
        return Ok(());
    }

    println!("Detected {} raw-HID device(s):", devices.len());
    for dev in devices {
        let kind = if dev.is_bootloader {
            "Vial Bootloader"
        } else if dev.is_vial {
            "Vial Keyboard"
        } else {
            "VIA/Raw-HID Device"
        };
        let product = if dev.product.is_empty() {
            "(unnamed)"
        } else {
            &dev.product
        };
        println!(
            "  [{}] {} — {} ({:04X}:{:04X}) serial=\"{}\"",
            dev.index, kind, product, dev.vid, dev.pid, dev.serial_number
        );
    }
    Ok(())
}

fn cmd_inspect_mock() -> Result<(), String> {
    let mut mock = MockVialKeyboard::new();
    let snap = inspect_keyboard(&mut mock).map_err(|e| e.to_string())?;
    print_snapshot(&snap);
    Ok(())
}

fn cmd_inspect_device(idx_text: &str) -> Result<(), String> {
    let index: usize = idx_text
        .parse()
        .map_err(|_| format!("Device index must be a non-negative number, got '{idx_text}'."))?;

    let devices = list_vial_devices().map_err(|e| e.to_string())?;
    let device = devices.get(index).ok_or_else(|| {
        format!(
            "No device at index {index}. Run 'list' first to see valid device numbers ({} found).",
            devices.len()
        )
    })?;

    if device.is_bootloader {
        return Err(
            "This device is in Vial bootloader mode and cannot be inspected as a keyboard. Replug or flash firmware first."
                .to_string(),
        );
    }
    if !device.is_vial {
        println!(
            "Note: This device does not advertise a Vial serial number. If it is a VIA-only keyboard, open it in the Vessil desktop app using Sideload JSON."
        );
    }

    println!(
        "Opening [{}] {} ({:04X}:{:04X}) in read-only mode...",
        device.index, device.product, device.vid, device.pid
    );
    let mut transport = RealHidTransport::open_path(&device.path).map_err(|e| e.to_string())?;
    let snap = inspect_keyboard(&mut transport).map_err(|e| e.to_string())?;
    print_snapshot(&snap);
    Ok(())
}

fn print_snapshot(snap: &KeyboardSnapshot) {
    let lock_state = if snap.unlocked {
        "Unlocked"
    } else if snap.unlock_in_progress {
        "Unlock in progress"
    } else {
        "Locked"
    };

    println!();
    println!("Keyboard:      {}", snap.name);
    println!(
        "Protocols:     VIA v{} / Vial v{}",
        snap.via_protocol, snap.vial_protocol
    );
    println!("Keyboard UID:  {}", snap.keyboard_uid);
    println!(
        "Matrix:        {} rows x {} cols ({} layers)",
        snap.rows, snap.cols, snap.layers
    );
    println!(
        "Definition:    {} bytes (compressed XZ/LZMA)",
        snap.definition_bytes
    );
    println!("Physical keys: {} slots parsed", snap.keys.len());
    println!(
        "Macros:        {} slots ({} / {} bytes)",
        snap.macro_count, snap.macro_used_bytes, snap.macro_memory
    );
    println!(
        "Dynamic:       {} TD / {} Combo / {} Override / {} AltRep",
        snap.tap_dance_count, snap.combo_count, snap.key_override_count, snap.alt_repeat_key_count
    );
    let mut light_parts = Vec::new();
    if snap.lighting.vialrgb.is_some() {
        light_parts.push("VialRGB");
    }
    if snap.lighting.rgblight.is_some() {
        light_parts.push("RGBLight");
    }
    if snap.lighting.backlight.is_some() {
        light_parts.push("Backlight");
    }
    if !light_parts.is_empty() {
        println!("Lighting:      {}", light_parts.join(" + "));
    }
    if !snap.supported_qmk_settings.is_empty() {
        println!(
            "QMK Settings:  {} supported",
            snap.supported_qmk_settings.len()
        );
    }
    println!(
        "Security:      {} (unlock keys: {:?})",
        lock_state, snap.unlock_keys
    );

    if !snap.layout_options.is_empty() {
        println!(
            "Layout opts:   {} defined (current value: {:?})",
            snap.layout_options.len(),
            snap.layout_options_value
        );
    }

    if let Some(layer0) = snap.keymap.first() {
        println!();
        println!("Layer 0 keymap:");
        for (r, row) in layer0.iter().enumerate() {
            let labels: Vec<String> = row
                .iter()
                .map(|k| {
                    if k.label.is_empty() {
                        format!("{:>7}", k.qmk_id)
                    } else {
                        format!("{:>7}", k.label)
                    }
                })
                .collect();
            println!("  Row {r}: {}", labels.join(" "));
        }
    }

    if let Some(enc0) = snap.encoders.first() {
        if !enc0.is_empty() {
            println!();
            println!("Layer 0 rotary encoders:");
            for enc in enc0 {
                println!(
                    "  Encoder {}: CW={} / CCW={}",
                    enc.encoder_index, enc.clockwise.qmk_id, enc.counter_clockwise.qmk_id
                );
            }
        }
    }
}
