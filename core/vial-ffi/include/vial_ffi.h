#ifndef VIAL_FFI_H
#define VIAL_FFI_H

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
void vial_free_string(char* ptr);

#ifdef __cplusplus
}
#endif

#endif /* VIAL_FFI_H */
