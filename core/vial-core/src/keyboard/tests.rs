use super::inspect::{
    decompress_definition, decompress_definition_with_limit, validate_xz_dictionary_limit,
    MAX_DECOMPRESSION_MEM_BYTES, XZ_MAGIC,
};
use super::*;
use crate::lighting::LightingUpdate;
use crate::macros::MacroAction;
use crate::mock::MockVialKeyboard;
use crate::protocol::{MAX_DEFINITION_BYTES, MSG_LEN};
use std::io::Cursor;

struct OversizedDefinitionTransport;

impl HidTransport for OversizedDefinitionTransport {
    fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError> {
        let mut resp = [0u8; MSG_LEN];
        match packet[0] {
            0x01 => {
                resp[0] = 0x01;
                resp[1..3].copy_from_slice(&9u16.to_be_bytes());
            }
            0xFE if packet[1] == 0x00 => {
                resp[0..4].copy_from_slice(&6u32.to_le_bytes());
            }
            0xFE if packet[1] == 0x01 => {
                let too_big = (MAX_DEFINITION_BYTES as u32) + 1;
                resp[0..4].copy_from_slice(&too_big.to_le_bytes());
            }
            _ => {}
        }
        Ok(resp)
    }
}

#[test]
fn rejects_oversized_definition() {
    let mut transport = OversizedDefinitionTransport;
    let err = inspect_keyboard(&mut transport).expect_err("should reject oversized payload");
    assert!(matches!(err, VialError::DefinitionTooLarge { .. }));
}

#[test]
fn decompresses_both_xz_and_lzma_definitions() {
    let sample = br#"{"name":"Format Test"}"#;

    let mut xz_bytes = Vec::new();
    lzma_rs::xz_compress(&mut Cursor::new(sample), &mut xz_bytes)
        .expect("xz_compress should succeed");
    assert!(xz_bytes.starts_with(&XZ_MAGIC));
    assert_eq!(decompress_definition(&xz_bytes).expect("xz"), sample);

    let mut lzma_bytes = Vec::new();
    lzma_rs::lzma_compress(&mut Cursor::new(sample), &mut lzma_bytes)
        .expect("lzma_compress should succeed");
    assert!(!lzma_bytes.starts_with(&XZ_MAGIC));
    assert_eq!(decompress_definition(&lzma_bytes).expect("lzma"), sample);

    let err = decompress_definition_with_limit(&xz_bytes, 8)
        .expect_err("should reject oversized decompressed payload");
    assert!(matches!(err, VialError::DefinitionTooLarge { .. }));
}

#[test]
fn mock_keyboard_round_trip_succeeds() {
    let mut mock = MockVialKeyboard::new();
    let snap = inspect_keyboard(&mut mock).expect("mock inspect should succeed");

    assert_eq!(snap.name, "Vessil Virtual 4x5");
    assert_eq!(snap.via_protocol, 9);
    assert_eq!(snap.vial_protocol, 6);
    assert_eq!((snap.rows, snap.cols, snap.layers), (4, 5, 2));
    assert!(!snap.unlocked);
    assert_eq!(snap.unlock_keys, vec![(0, 0), (0, 1)]);
    assert_eq!(snap.layout_options.len(), 1);
    assert_eq!(snap.layout_options_value, Some(0));
    assert!(snap.keys.iter().any(|k| k.layout_option == Some((0, 0))));
    assert!(snap.keys.iter().any(|k| k.layout_option == Some((0, 1))));
    assert_eq!(snap.keymap[0][0][0].qmk_id, "KC_ESC");
    assert_eq!(snap.keymap[0][1][0].qmk_id, "KC_Q");
    assert_eq!(snap.keymap[1][0][0].qmk_id, "KC_F1");
    assert_eq!(snap.encoders[0].len(), 1);
    assert_eq!(snap.encoders[0][0].clockwise.qmk_id, "KC_VOLU");
    assert_eq!(snap.encoders[0][0].counter_clockwise.qmk_id, "KC_VOLD");
    assert_eq!(snap.macro_count, 8);
    assert_eq!(snap.macro_memory, 512);
    assert_eq!(snap.macros.len(), 8);
    assert!(!snap.macros[0].is_empty());
    assert!(!snap.macros[1].is_empty());
    assert!(snap.macros[2].is_empty());
}

#[test]
fn macros_require_unlock_and_persist_after_reload() {
    let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");

    let mut draft = kb.snapshot().macros.clone();
    draft[2] = vec![
        MacroAction::Text {
            text: "test!".into(),
        },
        MacroAction::Delay { ms: 250 },
    ];

    // Saving while locked must fail cleanly.
    assert!(kb.set_macros(draft.clone()).is_err());

    // Unlock virtual keyboard and save.
    kb.unlock_start().expect("unlock start");
    for _ in 0..20 {
        if kb.unlock_poll().expect("unlock poll").unlocked {
            break;
        }
    }
    assert!(kb.snapshot().unlocked);

    let measure = kb.measure_macros(&draft).expect("measure macros");
    assert!(measure.fits);
    let saved = kb.set_macros(draft.clone()).expect("save macros");
    assert_eq!(saved.used_bytes, measure.used_bytes);

    let reloaded = kb.reload_macros().expect("reload macros");
    assert_eq!(reloaded.macros[2], draft[2]);
}

#[test]
fn dynamic_entries_edit_and_reload_on_mock() {
    let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
    assert_eq!(kb.snapshot().tap_dance_count, 4);
    assert_eq!(kb.snapshot().combo_count, 4);
    assert_eq!(kb.snapshot().key_override_count, 4);
    assert_eq!(kb.snapshot().alt_repeat_key_count, 4);

    let mut td = kb.snapshot().tap_dance[1].clone();
    td.on_tap = decode_keycode_for_protocol(0x0004, 6);
    td.tapping_term = 180;
    let saved_td = kb.set_tap_dance(1, td.clone()).expect("set td");
    assert_eq!(saved_td, td);

    let mut combo = kb.snapshot().combos[1].clone();
    combo.key1 = decode_keycode_for_protocol(0x0004, 6);
    combo.key2 = decode_keycode_for_protocol(0x0016, 6);
    combo.output = decode_keycode_for_protocol(0x0028, 6);
    kb.set_combo(1, combo.clone()).expect("set combo");

    // Bootloader reset keycode inside a combo must require unlock.
    let mut bad_combo = combo.clone();
    bad_combo.output = decode_keycode_for_protocol(0x7C00, 6);
    assert!(kb.set_combo(2, bad_combo).is_err());

    kb.reload().expect("reload");
    assert_eq!(kb.snapshot().tap_dance[1].tapping_term, 180);
    assert_eq!(kb.snapshot().combos[1].output.qmk_id, "KC_ENT");
}

#[test]
fn vial_keyboard_edit_unlock_matrix_and_lock_flow() {
    let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");

    // Edit keycode, encoder (CCW and CW), and layout options
    let updated = kb.set_keycode(0, 1, 0, 0x0004).expect("set keycode");
    assert_eq!(updated.qmk_id, "KC_A");
    assert_eq!(kb.snapshot().keymap[0][1][0].qmk_id, "KC_A");

    let enc = kb.set_encoder(0, 0, 0, 0x00A8).expect("set ccw encoder");
    assert_eq!(enc.counter_clockwise.qmk_id, "KC_MUTE");
    let enc_cw = kb.set_encoder(0, 0, 1, 0x00AE).expect("set cw encoder");
    assert_eq!(enc_cw.clockwise.qmk_id, "KC_MPLY");

    assert_eq!(kb.set_layout_options(1).expect("set layout opts"), 1);
    assert_eq!(kb.snapshot().layout_options_value, Some(1));

    // Matrix returns all false while locked
    kb.transport_mut()
        .set_matrix_key(1, 2, true)
        .expect("set mock matrix");
    let locked_matrix = kb.poll_matrix().expect("poll locked matrix");
    assert!(!locked_matrix[1][2]);

    // Unlock sequence counts down and unlocks
    let first = kb.unlock_start().expect("unlock start");
    assert!(!first.unlocked);
    assert!(first.unlock_in_progress);

    let mut unlocked = first.unlocked;
    for _ in 0..20 {
        let poll = kb.unlock_poll().expect("unlock poll");
        if poll.unlocked {
            unlocked = true;
            break;
        }
    }
    assert!(unlocked);
    assert!(kb.snapshot().unlocked);

    // Matrix now reflects simulated pressed switch
    let unlocked_matrix = kb.poll_matrix().expect("poll unlocked matrix");
    assert!(unlocked_matrix[1][2]);
    assert!(!unlocked_matrix[0][0]);

    // Re-lock hides matrix again
    kb.lock().expect("lock");
    assert!(!kb.snapshot().unlocked);
    let relocked_matrix = kb.poll_matrix().expect("poll relocked matrix");
    assert!(!relocked_matrix[1][2]);

    // Reload confirms persisted edits in mock transport
    kb.reload().expect("reload");
    assert_eq!(kb.snapshot().keymap[0][1][0].qmk_id, "KC_A");
    assert_eq!(
        kb.snapshot().encoders[0][0].counter_clockwise.qmk_id,
        "KC_MUTE"
    );
    assert_eq!(kb.snapshot().encoders[0][0].clockwise.qmk_id, "KC_MPLY");
    assert_eq!(kb.snapshot().layout_options_value, Some(1));
}

#[test]
fn lighting_and_qmk_settings_round_trip_and_reset_on_mock() {
    let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
    assert_eq!(kb.snapshot().supported_qmk_settings.len(), 21);

    let lighting = kb
        .set_lighting(LightingUpdate::VialRgbMode { mode: 13 })
        .expect("set rgb mode");
    assert_eq!(lighting.vialrgb.as_ref().unwrap().mode, 13);

    let lighting = kb
        .set_lighting(LightingUpdate::VialRgbSpeed { value: 210 })
        .expect("set rgb speed");
    assert_eq!(lighting.vialrgb.as_ref().unwrap().speed, 210);

    let lighting = kb
        .set_lighting(LightingUpdate::VialRgbColor {
            hue: 42,
            sat: 200,
            val: 160,
        })
        .expect("set rgb color");
    let vrgb = lighting.vialrgb.as_ref().unwrap();
    assert_eq!((vrgb.hue, vrgb.sat, vrgb.val), (42, 200, 160));
    kb.save_lighting().expect("save lighting");

    assert_eq!(kb.set_qmk_setting(7, 240).expect("set tapping term"), 240);

    kb.reload().expect("reload");
    let vrgb_after = kb.snapshot().lighting.vialrgb.as_ref().unwrap();
    assert_eq!(vrgb_after.mode, 13);
    assert_eq!(vrgb_after.speed, 210);
    assert_eq!(
        (vrgb_after.hue, vrgb_after.sat, vrgb_after.val),
        (42, 200, 160)
    );
    assert_eq!(kb.snapshot().qmk_settings.get(&7).copied(), Some(240));

    let reset = kb.reset_qmk_settings().expect("reset qmk settings");
    assert_eq!(reset.get(&7).copied(), Some(200));
}

#[test]
fn rejects_xz_stream_with_huge_lzma2_dictionary() {
    // Minimal crafted XZ header + block header declaring LZMA2 (0x21) with props=40 (4 GiB dict).
    let mut fake = Vec::new();
    fake.extend_from_slice(&XZ_MAGIC);
    fake.extend_from_slice(&[0x00, 0x01, 0x00, 0x00, 0x00, 0x00]); // stream flags + dummy CRC
    fake.extend_from_slice(&[0x01, 0x00, 0x21, 0x01, 40, 0x00, 0x00, 0x00]); // block hdr (8 bytes)
    let err = validate_xz_dictionary_limit(&fake, MAX_DECOMPRESSION_MEM_BYTES)
        .expect_err("must reject 4 GiB LZMA2 dictionary");
    assert!(matches!(err, VialError::Decompression(_)));
}

#[test]
fn layout_options_encode_decode_round_trip() {
    let opts = vec![
        LayoutOption {
            index: 0,
            name: "Split Bs".into(),
            choices: vec!["Off".into(), "On".into()], // 1 bit
        },
        LayoutOption {
            index: 1,
            name: "Bottom Row".into(),
            choices: vec!["A".into(), "B".into(), "C".into()], // 2 bits
        },
    ];
    let packed = encode_layout_options(&opts, &[1, 2]).expect("pack");
    assert_eq!(packed, 0b1_10);
    assert_eq!(decode_layout_options(&opts, packed), vec![1, 2]);
}

#[test]
fn read_only_blocks_writes_and_unlocks() {
    let mut kb = VialKeyboard::open(MockVialKeyboard::new()).expect("open mock");
    kb.set_read_only(true);
    assert!(kb.is_read_only());
    assert!(kb.set_keycode(0, 0, 0, 0x0004).is_err());
    assert!(kb.set_encoder(0, 0, 0, 0x00A8).is_err());
    assert!(kb.set_layout_options(1).is_err());
    assert!(kb.unlock_start().is_err());
    assert!(kb.save_lighting().is_err());
    assert!(kb.set_qmk_setting(7, 250).is_err());
    assert!(kb.reset_qmk_settings().is_err());
}

#[test]
fn sideload_v11_uses_v2_macros_and_blocks_vial_only_commands() {
    assert_eq!(effective_keycode_protocol(true, 12, 0), 6);
    assert_eq!(effective_keycode_protocol(true, 9, 0), 5);
    assert_eq!(effective_macro_protocol(true, 12, 0), 2);
    assert_eq!(effective_macro_protocol(true, 9, 0), 0);

    let def = serde_json::json!({
        "name": "Test VIA",
        "matrix": { "rows": 2, "cols": 2 },
        "layouts": { "keymap": [["0,0", "0,1"], ["1,0", "1,1"]] }
    });
    let transport = MockVialKeyboard::for_sideload_definition(&def).expect("sideload mock");
    let mut kb = VialKeyboard::open_with_sideload(transport, def).expect("open sideload");
    assert!(kb.snapshot().is_sideloaded);
    assert!(kb.unlock_start().is_err());
    assert!(kb.set_qmk_setting(7, 250).is_err());
}
