use super::*;

#[test]
fn decodes_basic_layer_and_fallback_keycodes() {
    assert_eq!(decode_keycode(0x0004).qmk_id, "KC_A");
    assert_eq!(decode_keycode(0x0001).label, "▽");
    assert_eq!(decode_keycode(0x00E3).mac_label.as_deref(), Some("⌘ Cmd"));
    assert_eq!(decode_keycode(0x5221).qmk_id, "MO(1)");
    assert_eq!(decode_keycode(0x412C).qmk_id, "LT(1, KC_SPC)");
    assert_eq!(decode_keycode(0x0106).qmk_id, "LCTL(KC_C)");
    assert_eq!(decode_keycode(0x212C).qmk_id, "LCTL_T(KC_SPC)");
    assert_eq!(decode_keycode(0x52A2).qmk_id, "OSM(MOD_LSFT)");
    assert_eq!(decode_keycode(0x7011).qmk_id, "NK_ON");
    assert_eq!(decode_keycode(0x7012).qmk_id, "NK_OFF");
    assert_eq!(decode_keycode(0x7013).qmk_id, "NK_TOGG");
    assert_eq!(decode_keycode(0x7C1A).qmk_id, "SC_LSPO");
    assert_eq!(decode_keycode(0x7C1B).qmk_id, "SC_RSPC");
    assert_eq!(decode_keycode(0x7C00).qmk_id, "QK_BOOT");
    assert_eq!(decode_keycode(0x00BE).qmk_id, "KC_BRID");
    assert_eq!(decode_keycode(0x00CD).qmk_id, "KC_MS_U");
    assert_eq!(decode_keycode(0x1004).qmk_id, "0x1004");
    assert_eq!(decode_keycode(0x7E00).label, "0x7E00");
}

#[test]
fn parses_any_keycode_expressions_and_aliases() {
    assert_eq!(parse_keycode("KC_A").unwrap(), 0x0004);
    assert_eq!(parse_keycode("  kc_bspace ").unwrap(), 0x002A);
    assert_eq!(parse_keycode("0x0029").unwrap(), 0x0029);
    assert_eq!(parse_keycode("41").unwrap(), 41);
    assert_eq!(parse_keycode("MO(2)").unwrap(), 0x5222);
    assert_eq!(parse_keycode("LT(1, KC_SPC)").unwrap(), 0x412C);
    assert_eq!(parse_keycode("LCTL(KC_C)").unwrap(), 0x0106);
    assert_eq!(parse_keycode("LCTL(LSFT(KC_C))").unwrap(), 0x0306);
    assert_eq!(parse_keycode("RCS(KC_TAB)").unwrap(), 0x132B);
    assert_eq!(parse_keycode("LCS(KC_TAB)").unwrap(), 0x032B);
    assert_eq!(parse_keycode("LCTL_T(KC_SPC)").unwrap(), 0x212C);
    assert_eq!(parse_keycode("OSM(MOD_LSFT)").unwrap(), 0x52A2);
    assert_eq!(parse_keycode("NK_ON").unwrap(), 0x7011);
    assert_eq!(parse_keycode("NK_OFF").unwrap(), 0x7012);
    assert_eq!(parse_keycode("NK_TOGG").unwrap(), 0x7013);
    assert_eq!(parse_keycode("SC_LSPO").unwrap(), 0x7C1A);
    assert_eq!(parse_keycode("SC_RSPC").unwrap(), 0x7C1B);
    assert_eq!(parse_keycode("QK_BOOT").unwrap(), 0x7C00);
    assert_eq!(parse_keycode("RESET").unwrap(), 0x7C00);
    assert_eq!(parse_keycode("_______").unwrap(), 0x0001);
    assert_eq!(parse_keycode("XXXXXXX").unwrap(), 0x0000);
    assert!(parse_keycode("MAGIC_NO_GUI").is_err());
    assert!(parse_keycode("KC_DOES_NOT_EXIST").is_err());
    assert!(parse_keycode("").is_err());
    assert!(parse_keycode("LT(20, KC_SPC)").is_err());
    // Deeply nested modifiers must error instead of overflowing the stack.
    let deep = format!("{}KC_A{}", "C(".repeat(64), ")".repeat(64));
    assert!(parse_keycode(&deep).is_err());
}

#[test]
fn vial_v5_layer_quantum_mouse_and_mod_tap_keycodes() {
    assert_eq!(decode_keycode_for_protocol(0x5011, 5).qmk_id, "TO(1)");
    assert_eq!(decode_keycode_for_protocol(0x5101, 5).qmk_id, "MO(1)");
    assert_eq!(decode_keycode_for_protocol(0x5200, 5).qmk_id, "DF(0)");
    assert_eq!(decode_keycode_for_protocol(0x5302, 5).qmk_id, "TG(2)");
    assert_eq!(decode_keycode_for_protocol(0x5401, 5).qmk_id, "OSL(1)");
    assert_eq!(
        decode_keycode_for_protocol(0x5502, 5).qmk_id,
        "OSM(MOD_LSFT)"
    );
    assert_eq!(decode_keycode_for_protocol(0x5803, 5).qmk_id, "TT(3)");
    assert_eq!(
        decode_keycode_for_protocol(0x612C, 5).qmk_id,
        "LCTL_T(KC_SPC)"
    );
    assert_eq!(decode_keycode_for_protocol(0x00F0, 5).qmk_id, "KC_MS_U");
    assert_eq!(decode_keycode_for_protocol(0x5C00, 5).qmk_id, "QK_BOOT");
    assert_eq!(decode_keycode_for_protocol(0x5CDF, 5).qmk_id, "EE_CLR");

    assert_eq!(parse_keycode_for_protocol("MO(1)", 5).unwrap(), 0x5101);
    assert_eq!(parse_keycode_for_protocol("TO(1)", 5).unwrap(), 0x5011);
    assert_eq!(parse_keycode_for_protocol("DF(0)", 5).unwrap(), 0x5200);
    assert_eq!(
        parse_keycode_for_protocol("OSM(MOD_LSFT)", 5).unwrap(),
        0x5502
    );
    assert_eq!(
        parse_keycode_for_protocol("LCTL_T(KC_SPC)", 5).unwrap(),
        0x612C
    );
    assert_eq!(parse_keycode_for_protocol("KC_MS_U", 5).unwrap(), 0x00F0);
    assert_eq!(parse_keycode_for_protocol("RESET", 5).unwrap(), 0x5C00);
    assert_eq!(parse_keycode_for_protocol("EEP_RST", 5).unwrap(), 0x5CDF);
    assert_eq!(parse_keycode_for_protocol("NK_ON", 5).unwrap(), 0x5C09);
    assert_eq!(parse_keycode_for_protocol("NK_OFF", 5).unwrap(), 0x5C12);
    assert_eq!(parse_keycode_for_protocol("NK_TOGG", 5).unwrap(), 0x5C14);
    assert_eq!(parse_keycode_for_protocol("SC_LSPO", 5).unwrap(), 0x5CD7);
    assert_eq!(parse_keycode_for_protocol("SC_RSPC", 5).unwrap(), 0x5CD8);

    let v5_cats = keycode_catalog_full(2, 4, 2, 5);
    let mods = v5_cats.iter().find(|c| c.id == "mods_tap").unwrap();
    assert!(mods.keycodes.iter().any(|k| k.code == 0x5502));
    assert!(mods.keycodes.iter().any(|k| k.code == 0x612C));
    let layers = v5_cats.iter().find(|c| c.id == "layers").unwrap();
    assert!(layers
        .keycodes
        .iter()
        .any(|k| k.qmk_id == "MO(1)" && k.code == 0x5101));
    assert!(layers
        .keycodes
        .iter()
        .any(|k| k.qmk_id == "TO(1)" && k.code == 0x5011));
}

#[test]
fn catalog_contains_expected_categories_and_mac_labels() {
    let cats = keycode_catalog(4);
    assert_eq!(cats.len(), 6);
    let mods = cats.iter().find(|c| c.id == "mods_tap").unwrap();
    let gui = mods
        .keycodes
        .iter()
        .find(|k| k.qmk_id == "KC_LGUI")
        .unwrap();
    assert_eq!(gui.mac_label.as_deref(), Some("⌘ Cmd"));
    let layers = cats.iter().find(|c| c.id == "layers").unwrap();
    assert_eq!(layers.keycodes.len(), 6 * 4);
}

#[test]
fn macro_keycodes_support_v5_and_v6_protocols() {
    assert_eq!(decode_keycode_for_protocol(0x7700, 6).qmk_id, "M0");
    assert_eq!(decode_keycode_for_protocol(0x770F, 6).qmk_id, "M15");
    assert_eq!(decode_keycode_for_protocol(0x5F12, 5).qmk_id, "M0");
    assert_eq!(decode_keycode_for_protocol(0x5F21, 5).qmk_id, "M15");

    assert_eq!(parse_keycode_for_protocol("M0", 6).unwrap(), 0x7700);
    assert_eq!(parse_keycode_for_protocol("m15", 6).unwrap(), 0x770F);
    assert_eq!(parse_keycode_for_protocol("MACRO2", 6).unwrap(), 0x7702);
    assert_eq!(parse_keycode_for_protocol("QK_MACRO_3", 6).unwrap(), 0x7703);

    assert_eq!(parse_keycode_for_protocol("M0", 5).unwrap(), 0x5F12);
    assert_eq!(parse_keycode_for_protocol("M15", 5).unwrap(), 0x5F21);
    assert!(parse_keycode_for_protocol("M200", 5).is_err());

    let v6_cats = keycode_catalog_for_keyboard(2, 8, 6);
    assert_eq!(v6_cats.len(), 7);
    let macros = v6_cats.iter().find(|c| c.id == "macros").unwrap();
    assert_eq!(macros.keycodes.len(), 8);
    assert_eq!(macros.keycodes[0].code, 0x7700);

    let v5_cats = keycode_catalog_for_keyboard(2, 4, 5);
    let v5_macros = v5_cats.iter().find(|c| c.id == "macros").unwrap();
    assert_eq!(v5_macros.keycodes[0].code, 0x5F12);

    assert_eq!(basic_keycode_printable_char(0x0004), Some('a'));
    assert_eq!(basic_keycode_printable_char(0x002C), Some(' '));
    assert_eq!(basic_keycode_printable_char(0x0027), Some('0'));
    assert_eq!(basic_keycode_printable_char(0x0028), None); // Enter
}

#[test]
fn tap_dance_and_repeat_keycodes_round_trip() {
    assert_eq!(decode_keycode_for_protocol(0x5700, 6).qmk_id, "TD(0)");
    assert_eq!(decode_keycode_for_protocol(0x570F, 5).qmk_id, "TD(15)");
    assert_eq!(parse_keycode_for_protocol("TD(0)", 6).unwrap(), 0x5700);
    assert_eq!(parse_keycode_for_protocol("td(12)", 5).unwrap(), 0x570C);
    assert_eq!(parse_keycode_for_protocol("QK_REP", 6).unwrap(), 0x7C79);
    assert_eq!(parse_keycode_for_protocol("QK_AREP", 6).unwrap(), 0x7C7A);

    let full = keycode_catalog_full(2, 4, 3, 6);
    assert_eq!(full.len(), 8);
    let td_cat = full.iter().find(|c| c.id == "tap_dance").unwrap();
    assert_eq!(td_cat.keycodes.len(), 3);
    assert_eq!(td_cat.keycodes[0].code, 0x5700);
}
