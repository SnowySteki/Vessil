using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace VialNewUi.WinUi;

/// <summary>
/// Options passed when launching the executable in automated release smoke-test mode.
/// </summary>
public sealed record SmokeTestOptions(string? ReportPath);

/// <summary>
/// Resolves where settings and error logs live, supporting standard AppData,
/// portable mode (when portable.txt sits beside the .exe), and custom --data-dir overrides.
/// </summary>
public static class AppStorage
{
    private static string? _customDataDirectory;

    public static void SetCustomDataDirectory(string path)
    {
        if (!string.IsNullOrWhiteSpace(path))
        {
            _customDataDirectory = Path.GetFullPath(path);
        }
    }

    /// <summary>
    /// True when portable.txt exists next to the app executable (and no --data-dir override is set).
    /// </summary>
    public static bool IsPortableMode =>
        string.IsNullOrEmpty(_customDataDirectory)
        && File.Exists(Path.Combine(AppContext.BaseDirectory, "portable.txt"));

    public static string DataDirectory
    {
        get
        {
            if (!string.IsNullOrEmpty(_customDataDirectory))
            {
                return _customDataDirectory;
            }
            if (IsPortableMode)
            {
                return Path.Combine(AppContext.BaseDirectory, "data");
            }
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Vial-NewUI");
        }
    }

    public static string SettingsPath => Path.Combine(DataDirectory, "settings.json");

    public static string ErrorLogPath => Path.Combine(DataDirectory, "error.log");
}

/// <summary>
/// Writes lightweight, size-capped error logs to error.log without ever throwing on I/O issues.
/// </summary>
public static class AppLog
{
    private const long MaxLogBytes = 256 * 1024;
    private const int TrimKeepBytes = 64 * 1024;
    private static readonly object Sync = new();

    public static void LogError(string source, Exception? ex, string? detail = null)
    {
        try
        {
            lock (Sync)
            {
                Directory.CreateDirectory(AppStorage.DataDirectory);
                string logPath = AppStorage.ErrorLogPath;

                // Keep only the most recent 64 KiB if the log file ever grows past 256 KiB.
                if (File.Exists(logPath) && new FileInfo(logPath).Length > MaxLogBytes)
                {
                    byte[] raw = File.ReadAllBytes(logPath);
                    int start = Math.Max(0, raw.Length - TrimKeepBytes);
                    byte[] tail = new byte[raw.Length - start];
                    Array.Copy(raw, start, tail, 0, tail.Length);
                    File.WriteAllBytes(logPath, tail);
                }

                var sb = new StringBuilder();
                sb.Append('[');
                sb.Append(DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ss.fffZ"));
                sb.Append("] [");
                sb.Append(source);
                sb.Append("] ");
                if (!string.IsNullOrWhiteSpace(detail))
                {
                    sb.Append(detail);
                    if (ex is not null)
                    {
                        sb.Append(" | ");
                    }
                }
                if (ex is not null)
                {
                    sb.Append(ex.GetType().Name);
                    sb.Append(": ");
                    sb.Append(ex.Message);
                    if (!string.IsNullOrWhiteSpace(ex.StackTrace))
                    {
                        sb.AppendLine();
                        sb.Append(ex.StackTrace);
                    }
                }
                sb.AppendLine();
                File.AppendAllText(logPath, sb.ToString(), Encoding.UTF8);
            }
        }
        catch
        {
            // Logging must never crash the app.
        }
    }
}

/// <summary>
/// Versioned JSON settings saved in app data (or ./data in portable mode).
/// </summary>
public sealed class AppSettings
{
    public const int CurrentVersion = 1;

    public int Version { get; set; } = CurrentVersion;
    public string Theme { get; set; } = "system";
    public string Backdrop { get; set; } = "mica";
    public bool UseMacLabels { get; set; }
    public int? WindowWidthDip { get; set; }
    public int? WindowHeightDip { get; set; }
    public bool WindowMaximized { get; set; }

    public void Normalize()
    {
        Theme = Theme switch
        {
            "light" or "dark" or "system" => Theme,
            _ => "system"
        };

        Backdrop = Backdrop switch
        {
            "mica" or "mica_alt" or "acrylic" or "solid" => Backdrop,
            _ => "mica"
        };

        if (WindowWidthDip.HasValue)
        {
            WindowWidthDip = Math.Clamp(WindowWidthDip.Value, 800, 4096);
        }
        if (WindowHeightDip.HasValue)
        {
            WindowHeightDip = Math.Clamp(WindowHeightDip.Value, 600, 2160);
        }
    }
}

/// <summary>
/// Reads and atomically writes settings.json using a sibling temp file + MoveFileExW replace.
/// Refuses to overwrite an existing settings file if reading it failed temporarily.
/// </summary>
public sealed class AppSettingsStore
{
    private const long MaxSettingsFileBytes = 64 * 1024;
    private const uint MoveFileReplaceExisting = 0x1;
    private const uint MoveFileWriteThrough = 0x8;
    private const int ErrorAccessDenied = 5;
    private const int ErrorSharingViolation = 32;

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        WriteIndented = true
    };

    private bool _canWriteToDisk = true;

    public AppSettings Load()
    {
        string path = AppStorage.SettingsPath;
        if (!File.Exists(path))
        {
            _canWriteToDisk = true;
            return new AppSettings();
        }

        try
        {
            var info = new FileInfo(path);
            if (info.Length > MaxSettingsFileBytes)
            {
                throw new InvalidDataException($"settings.json exceeds {MaxSettingsFileBytes} bytes ({info.Length}).");
            }

            string json = File.ReadAllText(path, Encoding.UTF8);
            AppSettings? loaded = JsonSerializer.Deserialize<AppSettings>(json, JsonOptions);
            if (loaded is null)
            {
                throw new InvalidDataException("settings.json parsed as null.");
            }
            if (loaded.Version != AppSettings.CurrentVersion)
            {
                throw new InvalidDataException(
                    $"Unsupported settings.json version {loaded.Version} (expected {AppSettings.CurrentVersion}).");
            }

            loaded.Normalize();
            _canWriteToDisk = true;
            return loaded;
        }
        catch (Exception ex)
        {
            // Never overwrite user data on disk when a read fails (file lock, bad edit, newer schema).
            _canWriteToDisk = false;
            AppLog.LogError("SettingsLoad", ex, $"Preserving existing {path}");
            return new AppSettings();
        }
    }

    public void Save(AppSettings settings)
    {
        if (!_canWriteToDisk)
        {
            return;
        }

        string destPath = AppStorage.SettingsPath;
        string? tmpPath = null;

        try
        {
            settings.Version = AppSettings.CurrentVersion;
            settings.Normalize();

            string json = JsonSerializer.Serialize(settings, JsonOptions);
            byte[] bytes = Encoding.UTF8.GetBytes(json);
            if (bytes.Length > MaxSettingsFileBytes)
            {
                throw new InvalidDataException($"Serialized settings exceed {MaxSettingsFileBytes} bytes.");
            }

            string dir = AppStorage.DataDirectory;
            Directory.CreateDirectory(dir);
            tmpPath = Path.Combine(
                dir,
                $".settings.json.{Environment.ProcessId}.{Stopwatch.GetTimestamp()}.tmp");

            using (var stream = new FileStream(tmpPath, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                stream.Write(bytes, 0, bytes.Length);
                stream.Flush(flushToDisk: true);
            }

            ReplaceFileAtomic(tmpPath, destPath);
            tmpPath = null;
        }
        catch (Exception ex)
        {
            AppLog.LogError("SettingsSave", ex, $"Failed writing {destPath}");
            if (tmpPath is not null)
            {
                try
                {
                    File.Delete(tmpPath);
                }
                catch
                {
                    // Best-effort cleanup of abandoned temp file.
                }
            }
        }
    }

    private static void ReplaceFileAtomic(string tempPath, string destPath)
    {
        int lastError = 0;
        for (int attempt = 0; attempt < 5; attempt++)
        {
            if (MoveFileExW(tempPath, destPath, MoveFileReplaceExisting | MoveFileWriteThrough))
            {
                return;
            }

            lastError = Marshal.GetLastWin32Error();
            if ((lastError == ErrorAccessDenied || lastError == ErrorSharingViolation) && attempt < 4)
            {
                Thread.Sleep(50);
                continue;
            }
            break;
        }

        throw new IOException($"Atomic replace failed with Win32 error {lastError}.", lastError);
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool MoveFileExW(string lpExistingFileName, string lpNewFileName, uint dwFlags);
}
