#ifndef VIAL_FFI_H
#define VIAL_FFI_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * All functions return a newly allocated UTF-8 JSON string in one of two shapes:
 *   Success: {"ok":true,"data":...}
 *   Error:   {"ok":false,"error":"..."}
 *
 * Always release every returned pointer by calling vial_free_string().
 */

char* vial_core_version(void);
char* vial_list_devices_json(void);
char* vial_inspect_mock_json(void);
char* vial_inspect_device_by_path_json(const char* path);

char* vial_open_mock_json(void);
char* vial_open_mock_sideload_json(const char* json_path);
char* vial_open_device_json(const char* path);
char* vial_open_device_sideload_json(const char* device_path, const char* json_path);
char* vial_session_set_read_only_json(uint64_t session_id, uint8_t read_only);
char* vial_close_session_json(uint64_t session_id);
char* vial_close_all_sessions_json(void);

char* vial_session_snapshot_json(uint64_t session_id);
char* vial_session_set_keycode_json(uint64_t session_id, uint8_t layer, uint8_t row, uint8_t col, uint16_t keycode);
char* vial_session_set_encoder_json(uint64_t session_id, uint8_t layer, uint8_t encoder_index, uint8_t dir, uint16_t keycode);
char* vial_session_set_layout_options_json(uint64_t session_id, uint32_t value);
char* vial_session_set_layout_option_values_json(uint64_t session_id, const char* values_json);

char* vial_session_unlock_start_json(uint64_t session_id);
char* vial_session_unlock_poll_json(uint64_t session_id);
char* vial_session_lock_json(uint64_t session_id);

char* vial_session_poll_matrix_json(uint64_t session_id);
char* vial_session_mock_set_matrix_key_json(uint64_t session_id, uint8_t row, uint8_t col, uint8_t pressed);

char* vial_keycode_catalog_full_json(uint8_t layer_count, uint8_t macro_count, uint8_t tap_dance_count, uint32_t vial_protocol);
char* vial_parse_keycode_for_protocol_json(const char* expr, uint32_t vial_protocol);

char* vial_measure_macros_json(uint8_t macro_count, uint16_t macro_memory, uint32_t macro_protocol, const char* macros_json);
char* vial_session_set_macros_json(uint64_t session_id, const char* macros_json);
char* vial_session_reload_macros_json(uint64_t session_id);
char* vial_optimize_macro_events_json(uint32_t keycode_protocol, uint32_t macro_protocol, const char* events_json, uint8_t include_delays);

char* vial_session_set_tap_dance_json(uint64_t session_id, uint8_t idx, const char* entry_json);
char* vial_session_set_combo_json(uint64_t session_id, uint8_t idx, const char* entry_json);
char* vial_session_set_key_override_json(uint64_t session_id, uint8_t idx, const char* entry_json);
char* vial_session_set_alt_repeat_key_json(uint64_t session_id, uint8_t idx, const char* entry_json);

char* vial_session_set_lighting_json(uint64_t session_id, const char* update_json);
char* vial_session_save_lighting_json(uint64_t session_id);

char* vial_qmk_settings_schema_json(void);
char* vial_session_set_qmk_setting_json(uint64_t session_id, uint16_t qsid, uint32_t value);
char* vial_session_reset_qmk_settings_json(uint64_t session_id);

char* vial_session_save_vil_json(uint64_t session_id, const char* file_path);
char* vial_session_load_vil_json(uint64_t session_id, const char* file_path, uint8_t ignore_uid);

void vial_free_string(char* ptr);

#ifdef __cplusplus
}
#endif

#endif /* VIAL_FFI_H */
