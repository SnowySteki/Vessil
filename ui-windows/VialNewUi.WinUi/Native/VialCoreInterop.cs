using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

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
    private static extern void vial_free_string(IntPtr ptr);

    public static string GetVersion()
    {
        return UnwrapEnvelope<string>(TakeAndFreeString(vial_core_version()));
    }

    public static List<DeviceInfoDto> ListDevices()
    {
        return UnwrapEnvelope<List<DeviceInfoDto>>(TakeAndFreeString(vial_list_devices_json()));
    }

    public static KeyboardSnapshotDto InspectMock()
    {
        return UnwrapEnvelope<KeyboardSnapshotDto>(TakeAndFreeString(vial_inspect_mock_json()));
    }

    public static KeyboardSnapshotDto InspectDeviceByPath(string devicePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(devicePath);
        byte[] pathUtf8 = Encoding.UTF8.GetBytes(devicePath + "\0");
        return UnwrapEnvelope<KeyboardSnapshotDto>(
            TakeAndFreeString(vial_inspect_device_by_path_json(pathUtf8))
        );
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
        FfiEnvelope<T>? envelope = JsonSerializer.Deserialize<FfiEnvelope<T>>(json, JsonOptions);
        if (envelope is null)
        {
            throw new InvalidOperationException("Could not parse JSON reply from vial_core.");
        }
        if (!envelope.Ok)
        {
            throw new InvalidOperationException(envelope.Error ?? "Unknown error from vial_core.");
        }
        if (envelope.Data is null)
        {
            throw new InvalidOperationException("vial_core reported success without data.");
        }
        return envelope.Data;
    }
}

public sealed class FfiEnvelope<T>
{
    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("data")]
    public T? Data { get; set; }

    [JsonPropertyName("error")]
    public string? Error { get; set; }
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

    public string DisplayText => string.IsNullOrEmpty(Label) ? string.Empty : Label;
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

    [JsonPropertyName("layout_options")]
    public List<LayoutOptionDto> LayoutOptions { get; set; } = [];

    [JsonPropertyName("keys")]
    public List<KeyGeometryDto> Keys { get; set; } = [];

    [JsonPropertyName("keymap")]
    public List<List<List<KeycodeLabelDto>>> Keymap { get; set; } = [];

    [JsonPropertyName("encoders")]
    public List<List<EncoderBindingDto>> Encoders { get; set; } = [];
}
