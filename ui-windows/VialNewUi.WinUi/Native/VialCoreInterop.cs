using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.ApplicationDirectory | DllImportSearchPath.System32)]

namespace VialNewUi.WinUi.Native;

/// <summary>
/// Thin C# wrapper around the shared Rust library (<c>vial_core.dll</c>).
/// Every Rust function returns a UTF-8 JSON envelope that must be freed with <c>vial_free_string</c>.
/// </summary>
public static class VialCoreClient
{
    private const string DllName = "vial_core";

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true
    };

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_core_version();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_list_devices_json();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_inspect_mock_json();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_inspect_device_by_path_json(byte[] pathUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_open_mock_json();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_open_mock_sideload_json(byte[] jsonPathUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_open_device_json(byte[] pathUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_open_device_sideload_json(byte[] devicePathUtf8, byte[] jsonPathUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_read_only_json(ulong sessionId, byte readOnly);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_close_session_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_close_all_sessions_json();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_snapshot_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_keycode_json(
        ulong sessionId,
        byte layer,
        byte row,
        byte col,
        ushort keycode);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_encoder_json(
        ulong sessionId,
        byte layer,
        byte encoderIndex,
        byte dir,
        ushort keycode);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_layout_options_json(ulong sessionId, uint value);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_layout_option_values_json(ulong sessionId, byte[] valuesJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_unlock_start_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_unlock_poll_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_lock_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_poll_matrix_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_mock_set_matrix_key_json(
        ulong sessionId,
        byte row,
        byte col,
        byte pressed);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_keycode_catalog_full_json(
        byte layerCount,
        byte macroCount,
        byte tapDanceCount,
        uint vialProtocol);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_tap_dance_json(
        ulong sessionId,
        byte idx,
        byte[] entryJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_combo_json(
        ulong sessionId,
        byte idx,
        byte[] entryJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_key_override_json(
        ulong sessionId,
        byte idx,
        byte[] entryJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_alt_repeat_key_json(
        ulong sessionId,
        byte idx,
        byte[] entryJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_lighting_json(ulong sessionId, byte[] updateJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_save_lighting_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_qmk_settings_schema_json();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_qmk_setting_json(ulong sessionId, ushort qsid, uint value);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_reset_qmk_settings_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_parse_keycode_for_protocol_json(byte[] exprUtf8, uint vialProtocol);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_measure_macros_json(
        byte macroCount,
        ushort macroMemory,
        uint macroProtocol,
        byte[] macrosJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_set_macros_json(ulong sessionId, byte[] macrosJsonUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_reload_macros_json(ulong sessionId);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_optimize_macro_events_json(
        uint keycodeProtocol,
        uint macroProtocol,
        byte[] eventsJsonUtf8,
        byte includeDelays);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_save_vil_json(ulong sessionId, byte[] filePathUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern IntPtr vial_session_load_vil_json(
        ulong sessionId,
        byte[] filePathUtf8,
        byte ignoreUid);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    private static extern void vial_free_string(IntPtr ptr);

    public static string GetVersion() =>
        UnwrapEnvelope<string>(TakeAndFreeString(vial_core_version()));

    public static List<DeviceInfoDto> ListDevices() =>
        UnwrapEnvelope<List<DeviceInfoDto>>(TakeAndFreeString(vial_list_devices_json()));

    public static KeyboardSnapshotDto InspectMock() =>
        UnwrapEnvelope<KeyboardSnapshotDto>(TakeAndFreeString(vial_inspect_mock_json()));

    public static KeyboardSnapshotDto InspectDeviceByPath(string devicePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(devicePath);
        return UnwrapEnvelope<KeyboardSnapshotDto>(
            TakeAndFreeString(vial_inspect_device_by_path_json(ToUtf8NullTerminated(devicePath))));
    }

    public static SessionOpenResultDto OpenMock() =>
        UnwrapEnvelope<SessionOpenResultDto>(TakeAndFreeString(vial_open_mock_json()));

    public static SessionOpenResultDto OpenMockSideload(string jsonPath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(jsonPath);
        return UnwrapEnvelope<SessionOpenResultDto>(
            TakeAndFreeString(vial_open_mock_sideload_json(ToUtf8NullTerminated(jsonPath))));
    }

    public static SessionOpenResultDto OpenDevice(string devicePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(devicePath);
        return UnwrapEnvelope<SessionOpenResultDto>(
            TakeAndFreeString(vial_open_device_json(ToUtf8NullTerminated(devicePath))));
    }

    public static SessionOpenResultDto OpenDeviceSideload(string devicePath, string jsonPath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(devicePath);
        ArgumentException.ThrowIfNullOrWhiteSpace(jsonPath);
        return UnwrapEnvelope<SessionOpenResultDto>(
            TakeAndFreeString(vial_open_device_sideload_json(
                ToUtf8NullTerminated(devicePath),
                ToUtf8NullTerminated(jsonPath))));
    }

    public static bool SetReadOnly(ulong sessionId, bool readOnly) =>
        UnwrapEnvelope<bool>(
            TakeAndFreeString(vial_session_set_read_only_json(sessionId, readOnly ? (byte)1 : (byte)0)));

    public static bool CloseSession(ulong sessionId) =>
        UnwrapEnvelope<bool>(TakeAndFreeString(vial_close_session_json(sessionId)));

    public static int CloseAllSessions() =>
        UnwrapEnvelope<int>(TakeAndFreeString(vial_close_all_sessions_json()));

    public static KeyboardSnapshotDto GetSessionSnapshot(ulong sessionId) =>
        UnwrapEnvelope<KeyboardSnapshotDto>(TakeAndFreeString(vial_session_snapshot_json(sessionId)));

    public static KeycodeLabelDto SetKeycode(ulong sessionId, byte layer, byte row, byte col, ushort keycode) =>
        UnwrapEnvelope<KeycodeLabelDto>(
            TakeAndFreeString(vial_session_set_keycode_json(sessionId, layer, row, col, keycode)));

    public static EncoderBindingDto SetEncoder(
        ulong sessionId,
        byte layer,
        byte encoderIndex,
        byte dir,
        ushort keycode) =>
        UnwrapEnvelope<EncoderBindingDto>(
            TakeAndFreeString(vial_session_set_encoder_json(sessionId, layer, encoderIndex, dir, keycode)));

    public static uint SetLayoutOptions(ulong sessionId, uint value) =>
        UnwrapEnvelope<uint>(TakeAndFreeString(vial_session_set_layout_options_json(sessionId, value)));

    public static uint SetLayoutOptionValues(ulong sessionId, List<uint> values)
    {
        ArgumentNullException.ThrowIfNull(values);
        string payload = JsonSerializer.Serialize(values, JsonOptions);
        return UnwrapEnvelope<uint>(
            TakeAndFreeString(vial_session_set_layout_option_values_json(
                sessionId,
                ToUtf8NullTerminated(payload))));
    }

    public static UnlockPollResultDto UnlockStart(ulong sessionId) =>
        UnwrapEnvelope<UnlockPollResultDto>(TakeAndFreeString(vial_session_unlock_start_json(sessionId)));

    public static UnlockPollResultDto UnlockPoll(ulong sessionId) =>
        UnwrapEnvelope<UnlockPollResultDto>(TakeAndFreeString(vial_session_unlock_poll_json(sessionId)));

    public static bool Lock(ulong sessionId) =>
        UnwrapEnvelope<bool>(TakeAndFreeString(vial_session_lock_json(sessionId)));

    public static bool[][] PollMatrix(ulong sessionId) =>
        UnwrapEnvelope<bool[][]>(TakeAndFreeString(vial_session_poll_matrix_json(sessionId)));

    public static bool MockSetMatrixKey(ulong sessionId, byte row, byte col, bool pressed) =>
        UnwrapEnvelope<bool>(
            TakeAndFreeString(vial_session_mock_set_matrix_key_json(sessionId, row, col, pressed ? (byte)1 : (byte)0)));

    public static List<KeycodeCategoryDto> GetKeycodeCatalogFull(
        byte layerCount,
        byte macroCount,
        byte tapDanceCount,
        uint vialProtocol) =>
        UnwrapEnvelope<List<KeycodeCategoryDto>>(
            TakeAndFreeString(vial_keycode_catalog_full_json(layerCount, macroCount, tapDanceCount, vialProtocol)));

    public static TapDanceEntryDto SetTapDance(ulong sessionId, byte idx, TapDanceEntryDto entry)
    {
        ArgumentNullException.ThrowIfNull(entry);
        return UnwrapEnvelope<TapDanceEntryDto>(
            TakeAndFreeString(vial_session_set_tap_dance_json(
                sessionId,
                idx,
                ToUtf8NullTerminated(JsonSerializer.Serialize(entry, JsonOptions)))));
    }

    public static ComboEntryDto SetCombo(ulong sessionId, byte idx, ComboEntryDto entry)
    {
        ArgumentNullException.ThrowIfNull(entry);
        return UnwrapEnvelope<ComboEntryDto>(
            TakeAndFreeString(vial_session_set_combo_json(
                sessionId,
                idx,
                ToUtf8NullTerminated(JsonSerializer.Serialize(entry, JsonOptions)))));
    }

    public static KeyOverrideEntryDto SetKeyOverride(ulong sessionId, byte idx, KeyOverrideEntryDto entry)
    {
        ArgumentNullException.ThrowIfNull(entry);
        return UnwrapEnvelope<KeyOverrideEntryDto>(
            TakeAndFreeString(vial_session_set_key_override_json(
                sessionId,
                idx,
                ToUtf8NullTerminated(JsonSerializer.Serialize(entry, JsonOptions)))));
    }

    public static AltRepeatKeyEntryDto SetAltRepeatKey(ulong sessionId, byte idx, AltRepeatKeyEntryDto entry)
    {
        ArgumentNullException.ThrowIfNull(entry);
        return UnwrapEnvelope<AltRepeatKeyEntryDto>(
            TakeAndFreeString(vial_session_set_alt_repeat_key_json(
                sessionId,
                idx,
                ToUtf8NullTerminated(JsonSerializer.Serialize(entry, JsonOptions)))));
    }

    public static LightingStateDto SetLighting(ulong sessionId, LightingUpdateDto update)
    {
        ArgumentNullException.ThrowIfNull(update);
        return UnwrapEnvelope<LightingStateDto>(
            TakeAndFreeString(vial_session_set_lighting_json(
                sessionId,
                ToUtf8NullTerminated(JsonSerializer.Serialize(update, JsonOptions)))));
    }

    public static bool SaveLighting(ulong sessionId) =>
        UnwrapEnvelope<bool>(TakeAndFreeString(vial_session_save_lighting_json(sessionId)));

    public static List<QmkSettingsTabDto> GetQmkSettingsSchema() =>
        UnwrapEnvelope<List<QmkSettingsTabDto>>(TakeAndFreeString(vial_qmk_settings_schema_json()));

    public static uint SetQmkSetting(ulong sessionId, ushort qsid, uint value) =>
        UnwrapEnvelope<uint>(TakeAndFreeString(vial_session_set_qmk_setting_json(sessionId, qsid, value)));

    public static Dictionary<string, uint> ResetQmkSettings(ulong sessionId) =>
        UnwrapEnvelope<Dictionary<string, uint>>(TakeAndFreeString(vial_session_reset_qmk_settings_json(sessionId)));

    public static KeycodeLabelDto ParseKeycodeForProtocol(string expression, uint vialProtocol) =>
        UnwrapEnvelope<KeycodeLabelDto>(
            TakeAndFreeString(vial_parse_keycode_for_protocol_json(
                ToUtf8NullTerminated(expression ?? string.Empty),
                vialProtocol)));

    public static MacroMeasureResultDto MeasureMacros(
        byte macroCount,
        ushort macroMemory,
        uint macroProtocol,
        List<List<MacroActionDto>> macros)
    {
        ArgumentNullException.ThrowIfNull(macros);
        string payload = JsonSerializer.Serialize(macros, JsonOptions);
        return UnwrapEnvelope<MacroMeasureResultDto>(
            TakeAndFreeString(vial_measure_macros_json(
                macroCount,
                macroMemory,
                macroProtocol,
                ToUtf8NullTerminated(payload))));
    }

    public static MacroSaveResultDto SetMacros(ulong sessionId, List<List<MacroActionDto>> macros)
    {
        ArgumentNullException.ThrowIfNull(macros);
        string payload = JsonSerializer.Serialize(macros, JsonOptions);
        return UnwrapEnvelope<MacroSaveResultDto>(
            TakeAndFreeString(vial_session_set_macros_json(sessionId, ToUtf8NullTerminated(payload))));
    }

    public static MacroSaveResultDto ReloadMacros(ulong sessionId) =>
        UnwrapEnvelope<MacroSaveResultDto>(
            TakeAndFreeString(vial_session_reload_macros_json(sessionId)));

    public static List<MacroActionDto> OptimizeMacroEvents(
        uint keycodeProtocol,
        uint macroProtocol,
        List<RecordedKeyEventDto> events,
        bool includeDelays)
    {
        ArgumentNullException.ThrowIfNull(events);
        string payload = JsonSerializer.Serialize(events, JsonOptions);
        return UnwrapEnvelope<List<MacroActionDto>>(
            TakeAndFreeString(vial_optimize_macro_events_json(
                keycodeProtocol,
                macroProtocol,
                ToUtf8NullTerminated(payload),
                includeDelays ? (byte)1 : (byte)0)));
    }

    public static bool SaveVil(ulong sessionId, string filePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(filePath);
        return UnwrapEnvelope<bool>(
            TakeAndFreeString(vial_session_save_vil_json(sessionId, ToUtf8NullTerminated(filePath))));
    }

    public static LoadVilResultDto LoadVil(ulong sessionId, string filePath, bool ignoreUid = false)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(filePath);
        return UnwrapEnvelope<LoadVilResultDto>(
            TakeAndFreeString(vial_session_load_vil_json(
                sessionId,
                ToUtf8NullTerminated(filePath),
                ignoreUid ? (byte)1 : (byte)0)));
    }

    private static byte[] ToUtf8NullTerminated(string text)
    {
        if (text.Contains('\0'))
        {
            throw new ArgumentException("FFI string argument cannot contain interior NUL characters.", nameof(text));
        }
        int byteCount = Encoding.UTF8.GetByteCount(text);
        byte[] buffer = new byte[byteCount + 1];
        Encoding.UTF8.GetBytes(text, 0, text.Length, buffer, 0);
        return buffer;
    }

    private static string TakeAndFreeString(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero)
        {
            throw new InvalidOperationException("vial_core returned a null string pointer.");
        }

        try
        {
            return Marshal.PtrToStringUTF8(ptr)
                ?? throw new InvalidOperationException("vial_core returned invalid UTF-8 text.");
        }
        finally
        {
            vial_free_string(ptr);
        }
    }

    private static T UnwrapEnvelope<T>(string json)
    {
        JsonDocument doc;
        try
        {
            doc = JsonDocument.Parse(json);
        }
        catch (JsonException ex)
        {
            throw new InvalidOperationException($"Could not parse JSON reply from vial_core: {ex.Message}", ex);
        }

        using (doc)
        {
            JsonElement root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
            {
                throw new InvalidOperationException("vial_core returned a non-object JSON envelope.");
            }
            if (!root.TryGetProperty("ok", out JsonElement okElem) || okElem.ValueKind is not (JsonValueKind.True or JsonValueKind.False))
            {
                throw new InvalidOperationException("vial_core JSON envelope is missing boolean 'ok'.");
            }
            if (!okElem.GetBoolean())
            {
                string errorMsg = root.TryGetProperty("error", out JsonElement errElem) && errElem.ValueKind == JsonValueKind.String
                    ? errElem.GetString() ?? "Unknown error from vial_core."
                    : "Unknown error from vial_core.";
                throw new InvalidOperationException(errorMsg);
            }
            if (!root.TryGetProperty("data", out JsonElement dataElem) || dataElem.ValueKind == JsonValueKind.Null)
            {
                throw new InvalidOperationException("vial_core reported success without data.");
            }

            T? result = dataElem.Deserialize<T>(JsonOptions);
            if (result is null)
            {
                throw new InvalidOperationException("Could not deserialize data payload from vial_core.");
            }
            return result;
        }
    }
}

public sealed class SessionOpenResultDto
{
    [JsonPropertyName("session_id")]
    public ulong SessionId { get; set; }

    [JsonPropertyName("read_only")]
    public bool ReadOnly { get; set; }

    [JsonPropertyName("snapshot")]
    public KeyboardSnapshotDto Snapshot { get; set; } = new();
}

/// <summary>
/// Strongly typed lighting update sent to <c>vial_session_set_lighting_json</c>.
/// Matches Rust's tagged <c>LightingUpdate</c> enum.
/// </summary>
public sealed class LightingUpdateDto
{
    [JsonPropertyName("type")]
    public string Type { get; init; } = string.Empty;

    [JsonPropertyName("value")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public byte? Value { get; init; }

    [JsonPropertyName("enabled")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public bool? Enabled { get; init; }

    [JsonPropertyName("effect")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public byte? Effect { get; init; }

    [JsonPropertyName("mode")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public ushort? Mode { get; init; }

    [JsonPropertyName("hue")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public byte? Hue { get; init; }

    [JsonPropertyName("sat")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public byte? Sat { get; init; }

    [JsonPropertyName("val")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public byte? Val { get; init; }

    public static LightingUpdateDto BacklightBrightness(byte value) =>
        new() { Type = "backlight_brightness", Value = value };

    public static LightingUpdateDto BacklightBreathing(bool enabled) =>
        new() { Type = "backlight_breathing", Enabled = enabled };

    public static LightingUpdateDto RgblightBrightness(byte value) =>
        new() { Type = "rgblight_brightness", Value = value };

    public static LightingUpdateDto RgblightEffect(byte effect) =>
        new() { Type = "rgblight_effect", Effect = effect };

    public static LightingUpdateDto RgblightSpeed(byte value) =>
        new() { Type = "rgblight_speed", Value = value };

    public static LightingUpdateDto RgblightColor(byte hue, byte sat, byte val) =>
        new() { Type = "rgblight_color", Hue = hue, Sat = sat, Val = val };

    public static LightingUpdateDto VialRgbMode(ushort mode) =>
        new() { Type = "vial_rgb_mode", Mode = mode };

    public static LightingUpdateDto VialRgbSpeed(byte value) =>
        new() { Type = "vial_rgb_speed", Value = value };

    public static LightingUpdateDto VialRgbColor(byte hue, byte sat, byte val) =>
        new() { Type = "vial_rgb_color", Hue = hue, Sat = sat, Val = val };
}

public sealed class UnlockPollResultDto
{
    [JsonPropertyName("unlocked")]
    public bool Unlocked { get; set; }

    [JsonPropertyName("unlock_in_progress")]
    public bool UnlockInProgress { get; set; }

    [JsonPropertyName("counter")]
    public byte Counter { get; set; }
}

public sealed class KeycodeEntryDto
{
    [JsonPropertyName("code")]
    public ushort Code { get; set; }

    [JsonPropertyName("qmk_id")]
    public string QmkId { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("mac_label")]
    public string? MacLabel { get; set; }

    [JsonPropertyName("category")]
    public string Category { get; set; } = string.Empty;

    [JsonPropertyName("aliases")]
    public List<string> Aliases { get; set; } = [];

    public string GetDisplayLabel(bool useMacLabels) =>
        useMacLabels && !string.IsNullOrEmpty(MacLabel) ? MacLabel : Label;
}

public sealed class KeycodeCategoryDto
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("keycodes")]
    public List<KeycodeEntryDto> Keycodes { get; set; } = [];
}

public sealed class RestoreSummaryDto
{
    [JsonPropertyName("keys_updated")]
    public int KeysUpdated { get; set; }

    [JsonPropertyName("encoders_updated")]
    public int EncodersUpdated { get; set; }

    [JsonPropertyName("layout_options_updated")]
    public bool LayoutOptionsUpdated { get; set; }

    [JsonPropertyName("skipped_out_of_bounds")]
    public int SkippedOutOfBounds { get; set; }

    [JsonPropertyName("macros_updated")]
    public int MacrosUpdated { get; set; }

    [JsonPropertyName("macros_skipped_locked")]
    public bool MacrosSkippedLocked { get; set; }

    [JsonPropertyName("tap_dances_updated")]
    public int TapDancesUpdated { get; set; }

    [JsonPropertyName("combos_updated")]
    public int CombosUpdated { get; set; }

    [JsonPropertyName("key_overrides_updated")]
    public int KeyOverridesUpdated { get; set; }

    [JsonPropertyName("alt_repeat_keys_updated")]
    public int AltRepeatKeysUpdated { get; set; }

    [JsonPropertyName("settings_updated")]
    public int SettingsUpdated { get; set; }
}

public sealed class TapDanceEntryDto
{
    [JsonPropertyName("on_tap")]
    public KeycodeLabelDto OnTap { get; set; } = new();

    [JsonPropertyName("on_hold")]
    public KeycodeLabelDto OnHold { get; set; } = new();

    [JsonPropertyName("on_double_tap")]
    public KeycodeLabelDto OnDoubleTap { get; set; } = new();

    [JsonPropertyName("on_tap_hold")]
    public KeycodeLabelDto OnTapHold { get; set; } = new();

    [JsonPropertyName("tapping_term")]
    public ushort TappingTerm { get; set; } = 200;

    public TapDanceEntryDto Clone() => new()
    {
        OnTap = CloneLabel(OnTap),
        OnHold = CloneLabel(OnHold),
        OnDoubleTap = CloneLabel(OnDoubleTap),
        OnTapHold = CloneLabel(OnTapHold),
        TappingTerm = TappingTerm
    };

    private static KeycodeLabelDto CloneLabel(KeycodeLabelDto s) =>
        new() { Code = s.Code, QmkId = s.QmkId, Label = s.Label };
}

public sealed class ComboEntryDto
{
    [JsonPropertyName("key1")]
    public KeycodeLabelDto Key1 { get; set; } = new();

    [JsonPropertyName("key2")]
    public KeycodeLabelDto Key2 { get; set; } = new();

    [JsonPropertyName("key3")]
    public KeycodeLabelDto Key3 { get; set; } = new();

    [JsonPropertyName("key4")]
    public KeycodeLabelDto Key4 { get; set; } = new();

    [JsonPropertyName("output")]
    public KeycodeLabelDto Output { get; set; } = new();

    public ComboEntryDto Clone() => new()
    {
        Key1 = CloneLabel(Key1),
        Key2 = CloneLabel(Key2),
        Key3 = CloneLabel(Key3),
        Key4 = CloneLabel(Key4),
        Output = CloneLabel(Output)
    };

    private static KeycodeLabelDto CloneLabel(KeycodeLabelDto s) =>
        new() { Code = s.Code, QmkId = s.QmkId, Label = s.Label };
}

public sealed class KeyOverrideEntryDto
{
    [JsonPropertyName("trigger")]
    public KeycodeLabelDto Trigger { get; set; } = new();

    [JsonPropertyName("replacement")]
    public KeycodeLabelDto Replacement { get; set; } = new();

    [JsonPropertyName("layers")]
    public ushort Layers { get; set; } = 0xFFFF;

    [JsonPropertyName("trigger_mods")]
    public byte TriggerMods { get; set; }

    [JsonPropertyName("negative_mod_mask")]
    public byte NegativeModMask { get; set; }

    [JsonPropertyName("suppressed_mods")]
    public byte SuppressedMods { get; set; }

    [JsonPropertyName("options")]
    public byte Options { get; set; }

    public KeyOverrideEntryDto Clone() => new()
    {
        Trigger = new KeycodeLabelDto { Code = Trigger.Code, QmkId = Trigger.QmkId, Label = Trigger.Label },
        Replacement = new KeycodeLabelDto { Code = Replacement.Code, QmkId = Replacement.QmkId, Label = Replacement.Label },
        Layers = Layers,
        TriggerMods = TriggerMods,
        NegativeModMask = NegativeModMask,
        SuppressedMods = SuppressedMods,
        Options = Options
    };
}

public sealed class AltRepeatKeyEntryDto
{
    [JsonPropertyName("keycode")]
    public KeycodeLabelDto Keycode { get; set; } = new();

    [JsonPropertyName("alt_keycode")]
    public KeycodeLabelDto AltKeycode { get; set; } = new();

    [JsonPropertyName("allowed_mods")]
    public byte AllowedMods { get; set; }

    [JsonPropertyName("options")]
    public byte Options { get; set; }

    public AltRepeatKeyEntryDto Clone() => new()
    {
        Keycode = new KeycodeLabelDto { Code = Keycode.Code, QmkId = Keycode.QmkId, Label = Keycode.Label },
        AltKeycode = new KeycodeLabelDto { Code = AltKeycode.Code, QmkId = AltKeycode.QmkId, Label = AltKeycode.Label },
        AllowedMods = AllowedMods,
        Options = Options
    };
}

public sealed class MacroActionDto
{
    [JsonPropertyName("type")]
    public string Type { get; set; } = "text";

    [JsonPropertyName("text")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Text { get; set; }

    [JsonPropertyName("keycodes")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public List<KeycodeLabelDto>? Keycodes { get; set; }

    [JsonPropertyName("ms")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public uint? Ms { get; set; }

    public MacroActionDto Clone() => new()
    {
        Type = Type,
        Text = Text,
        Keycodes = Keycodes?.Select(k => new KeycodeLabelDto
        {
            Code = k.Code,
            QmkId = k.QmkId,
            Label = k.Label
        }).ToList(),
        Ms = Ms
    };
}

public sealed class MacroMeasureResultDto
{
    [JsonPropertyName("used_bytes")]
    public int UsedBytes { get; set; }

    [JsonPropertyName("total_bytes")]
    public int TotalBytes { get; set; }

    [JsonPropertyName("fits")]
    public bool Fits { get; set; }

    [JsonPropertyName("per_macro_bytes")]
    public List<int> PerMacroBytes { get; set; } = [];
}

public sealed class MacroSaveResultDto
{
    [JsonPropertyName("used_bytes")]
    public int UsedBytes { get; set; }

    [JsonPropertyName("total_bytes")]
    public int TotalBytes { get; set; }

    [JsonPropertyName("macros")]
    public List<List<MacroActionDto>> Macros { get; set; } = [];
}

public sealed class RecordedKeyEventDto
{
    [JsonPropertyName("keycode")]
    public ushort Keycode { get; set; }

    [JsonPropertyName("is_down")]
    public bool IsDown { get; set; }

    [JsonPropertyName("delay_ms")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public uint? DelayMs { get; set; }
}

public sealed class LoadVilResultDto
{
    [JsonPropertyName("summary")]
    public RestoreSummaryDto Summary { get; set; } = new();

    [JsonPropertyName("snapshot")]
    public KeyboardSnapshotDto Snapshot { get; set; } = new();
}

public sealed class DeviceInfoDto
{
    [JsonPropertyName("index")]
    public int Index { get; set; }

    [JsonPropertyName("vid")]
    public ushort Vid { get; set; }

    [JsonPropertyName("pid")]
    public ushort Pid { get; set; }

    [JsonPropertyName("manufacturer")]
    public string Manufacturer { get; set; } = string.Empty;

    [JsonPropertyName("product")]
    public string Product { get; set; } = string.Empty;

    [JsonPropertyName("serial_number")]
    public string SerialNumber { get; set; } = string.Empty;

    [JsonPropertyName("path")]
    public string Path { get; set; } = string.Empty;

    [JsonPropertyName("is_vial")]
    public bool IsVial { get; set; }

    [JsonPropertyName("is_bootloader")]
    public bool IsBootloader { get; set; }

    public string DisplayName
    {
        get
        {
            string name = string.IsNullOrWhiteSpace(Product) ? "Unnamed Keyboard" : Product;
            string kind = IsBootloader ? "Bootloader" : (IsVial ? "Vial" : "VIA/HID");
            return $"{name} ({Vid:X4}:{Pid:X4}, {kind})";
        }
    }
}

public sealed class KeycodeLabelDto
{
    [JsonPropertyName("code")]
    public ushort Code { get; set; }

    [JsonPropertyName("qmk_id")]
    public string QmkId { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("mac_label")]
    public string? MacLabel { get; set; }

    public string DisplayText => string.IsNullOrEmpty(Label) ? string.Empty : Label;

    public string GetDisplayLabel(bool useMacLabels) =>
        useMacLabels && !string.IsNullOrEmpty(MacLabel) ? MacLabel : DisplayText;
}

public sealed class LayoutOptionDto
{
    [JsonPropertyName("index")]
    public int Index { get; set; }

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("choices")]
    public List<string> Choices { get; set; } = [];
}

public sealed class EncoderBindingDto
{
    [JsonPropertyName("encoder_index")]
    public byte EncoderIndex { get; set; }

    [JsonPropertyName("clockwise")]
    public KeycodeLabelDto Clockwise { get; set; } = new();

    [JsonPropertyName("counter_clockwise")]
    public KeycodeLabelDto CounterClockwise { get; set; } = new();
}

public sealed class KeyGeometryDto
{
    [JsonPropertyName("x")]
    public double X { get; set; }

    [JsonPropertyName("y")]
    public double Y { get; set; }

    [JsonPropertyName("width")]
    public double Width { get; set; } = 1.0;

    [JsonPropertyName("height")]
    public double Height { get; set; } = 1.0;

    [JsonPropertyName("x2")]
    public double X2 { get; set; }

    [JsonPropertyName("y2")]
    public double Y2 { get; set; }

    [JsonPropertyName("width2")]
    public double Width2 { get; set; } = 1.0;

    [JsonPropertyName("height2")]
    public double Height2 { get; set; } = 1.0;

    [JsonPropertyName("rotation_angle")]
    public double RotationAngle { get; set; }

    [JsonPropertyName("rotation_x")]
    public double RotationX { get; set; }

    [JsonPropertyName("rotation_y")]
    public double RotationY { get; set; }

    [JsonPropertyName("row")]
    public byte? Row { get; set; }

    [JsonPropertyName("col")]
    public byte? Col { get; set; }

    [JsonPropertyName("encoder_index")]
    public byte? EncoderIndex { get; set; }

    [JsonPropertyName("encoder_dir")]
    public byte? EncoderDir { get; set; }

    [JsonPropertyName("layout_option")]
    public List<byte>? LayoutOption { get; set; }

    [JsonPropertyName("is_decal")]
    public bool IsDecal { get; set; }
}

public sealed class KeyboardSnapshotDto
{
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("via_protocol")]
    public ushort ViaProtocol { get; set; }

    [JsonPropertyName("vial_protocol")]
    public uint VialProtocol { get; set; }

    [JsonPropertyName("keyboard_uid")]
    public string KeyboardUid { get; set; } = string.Empty;

    [JsonPropertyName("rows")]
    public byte Rows { get; set; }

    [JsonPropertyName("cols")]
    public byte Cols { get; set; }

    [JsonPropertyName("layers")]
    public byte Layers { get; set; }

    [JsonPropertyName("unlocked")]
    public bool Unlocked { get; set; }

    [JsonPropertyName("unlock_in_progress")]
    public bool UnlockInProgress { get; set; }

    [JsonPropertyName("unlock_keys")]
    public List<List<byte>> UnlockKeys { get; set; } = [];

    [JsonPropertyName("definition_bytes")]
    public int DefinitionBytes { get; set; }

    [JsonPropertyName("layout_options_value")]
    public uint? LayoutOptionsValue { get; set; }

    [JsonPropertyName("layout_option_values")]
    public List<uint> LayoutOptionValues { get; set; } = [];

    [JsonPropertyName("layout_options")]
    public List<LayoutOptionDto> LayoutOptions { get; set; } = [];

    [JsonPropertyName("keys")]
    public List<KeyGeometryDto> Keys { get; set; } = [];

    [JsonPropertyName("keymap")]
    public List<List<List<KeycodeLabelDto>>> Keymap { get; set; } = [];

    [JsonPropertyName("encoders")]
    public List<List<EncoderBindingDto>> Encoders { get; set; } = [];

    [JsonPropertyName("macro_count")]
    public byte MacroCount { get; set; }

    [JsonPropertyName("macro_memory")]
    public ushort MacroMemory { get; set; }

    [JsonPropertyName("macro_used_bytes")]
    public int MacroUsedBytes { get; set; }

    [JsonPropertyName("macros")]
    public List<List<MacroActionDto>> Macros { get; set; } = [];

    [JsonPropertyName("tap_dance_count")]
    public byte TapDanceCount { get; set; }

    [JsonPropertyName("combo_count")]
    public byte ComboCount { get; set; }

    [JsonPropertyName("key_override_count")]
    public byte KeyOverrideCount { get; set; }

    [JsonPropertyName("alt_repeat_key_count")]
    public byte AltRepeatKeyCount { get; set; }

    [JsonPropertyName("tap_dance")]
    public List<TapDanceEntryDto> TapDance { get; set; } = [];

    [JsonPropertyName("combos")]
    public List<ComboEntryDto> Combos { get; set; } = [];

    [JsonPropertyName("key_overrides")]
    public List<KeyOverrideEntryDto> KeyOverrides { get; set; } = [];

    [JsonPropertyName("alt_repeat_keys")]
    public List<AltRepeatKeyEntryDto> AltRepeatKeys { get; set; } = [];

    [JsonPropertyName("is_sideloaded")]
    public bool IsSideloaded { get; set; }

    [JsonPropertyName("effective_keycode_protocol")]
    public uint EffectiveKeycodeProtocol { get; set; }

    [JsonPropertyName("effective_macro_protocol")]
    public uint EffectiveMacroProtocol { get; set; }

    [JsonPropertyName("macro_supports_delays")]
    public bool MacroSupportsDelays { get; set; }

    [JsonPropertyName("macro_supports_ext_keycodes")]
    public bool MacroSupportsExtKeycodes { get; set; }

    [JsonPropertyName("read_only")]
    public bool ReadOnly { get; set; }

    [JsonPropertyName("lighting")]
    public LightingStateDto Lighting { get; set; } = new();

    [JsonPropertyName("supported_qmk_settings")]
    public List<ushort> SupportedQmkSettings { get; set; } = [];

    [JsonPropertyName("qmk_settings")]
    public Dictionary<string, uint> QmkSettings { get; set; } = [];
}

public sealed class QmkSettingsFieldDto
{
    [JsonPropertyName("qsid")]
    public ushort Qsid { get; set; }

    [JsonPropertyName("type")]
    public string FieldType { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("width")]
    public byte Width { get; set; } = 1;

    [JsonPropertyName("bit")]
    public byte Bit { get; set; }

    [JsonPropertyName("min")]
    public long? Min { get; set; }

    [JsonPropertyName("max")]
    public long? Max { get; set; }
}

public sealed class QmkSettingsTabDto
{
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("fields")]
    public List<QmkSettingsFieldDto> Fields { get; set; } = [];
}

public sealed class LightingEffectInfoDto
{
    [JsonPropertyName("id")]
    public ushort Id { get; set; }

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("uses_color")]
    public bool UsesColor { get; set; }

    public override string ToString() => Name;
}

public sealed class BacklightStateDto
{
    [JsonPropertyName("brightness")]
    public byte Brightness { get; set; }

    [JsonPropertyName("breathing")]
    public bool Breathing { get; set; }
}

public sealed class RgblightStateDto
{
    [JsonPropertyName("brightness")]
    public byte Brightness { get; set; }

    [JsonPropertyName("effect")]
    public byte Effect { get; set; }

    [JsonPropertyName("speed")]
    public byte Speed { get; set; }

    [JsonPropertyName("hue")]
    public byte Hue { get; set; }

    [JsonPropertyName("sat")]
    public byte Sat { get; set; }

    [JsonPropertyName("effects")]
    public List<LightingEffectInfoDto> Effects { get; set; } = [];
}

public sealed class VialRgbStateDto
{
    [JsonPropertyName("version")]
    public ushort Version { get; set; }

    [JsonPropertyName("maximum_brightness")]
    public byte MaximumBrightness { get; set; }

    [JsonPropertyName("mode")]
    public ushort Mode { get; set; }

    [JsonPropertyName("speed")]
    public byte Speed { get; set; }

    [JsonPropertyName("hue")]
    public byte Hue { get; set; }

    [JsonPropertyName("sat")]
    public byte Sat { get; set; }

    [JsonPropertyName("val")]
    public byte Val { get; set; }

    [JsonPropertyName("supported_effects")]
    public List<LightingEffectInfoDto> SupportedEffects { get; set; } = [];
}

public sealed class LightingStateDto
{
    [JsonPropertyName("backlight")]
    public BacklightStateDto? Backlight { get; set; }

    [JsonPropertyName("rgblight")]
    public RgblightStateDto? Rgblight { get; set; }

    [JsonPropertyName("vialrgb")]
    public VialRgbStateDto? VialRgb { get; set; }
}
