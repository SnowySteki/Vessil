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
                "Vessil");
        }
    }

    public static string SettingsPath => Path.Combine(DataDirectory, "settings.json");

    public static string ErrorLogPath => Path.Combine(DataDirectory, "error.log");
}

internal static class AtomicFileWin32
{
    private const uint MoveFileReplaceExisting = 0x1;
    private const uint MoveFileWriteThrough = 0x8;
    internal const int ErrorAccessDenied = 5;
    internal const int ErrorSharingViolation = 32;
    internal const int ErrorLockViolation = 33;

    public static void ReplaceAtomic(string tempPath, string destPath)
    {
        int lastError = 0;
        for (int attempt = 0; attempt < 5; attempt++)
        {
            if (MoveFileExW(tempPath, destPath, MoveFileReplaceExisting | MoveFileWriteThrough))
            {
                return;
            }

            lastError = Marshal.GetLastWin32Error();
            bool retryable = lastError is ErrorAccessDenied or ErrorSharingViolation or ErrorLockViolation;
            if (retryable && attempt < 4)
            {
                Thread.Sleep(50);
                continue;
            }
            break;
        }

        int hresult = lastError != 0 ? (int)((uint)lastError | 0x80070000u) : unchecked((int)0x80004005);
        throw new IOException($"Atomic replace failed with Win32 error {lastError}.", hresult);
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool MoveFileExW(string lpExistingFileName, string lpNewFileName, uint dwFlags);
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

                // Trim atomically at a UTF-8 line boundary if the log ever grows past 256 KiB.
                TrimIfOversized(logPath);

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

    private static void TrimIfOversized(string logPath)
    {
        var info = new FileInfo(logPath);
        if (!info.Exists || info.Length <= MaxLogBytes)
        {
            return;
        }

        string dir = Path.GetDirectoryName(logPath) ?? AppStorage.DataDirectory;
        string tmpPath = Path.Combine(dir, $".error.log.{Environment.ProcessId}.{Stopwatch.GetTimestamp()}.tmp");
        try
        {
            using (var input = new FileStream(logPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
            {
                long startOffset = Math.Max(0, input.Length - TrimKeepBytes);
                input.Seek(startOffset, SeekOrigin.Begin);

                // Advance past the next newline so we never split a line or multi-byte UTF-8 character.
                if (startOffset > 0)
                {
                    int b;
                    while ((b = input.ReadByte()) != -1)
                    {
                        if (b == '\n')
                        {
                            break;
                        }
                    }
                }

                using var output = new FileStream(tmpPath, FileMode.CreateNew, FileAccess.Write, FileShare.None);
                input.CopyTo(output);
                output.Flush(flushToDisk: true);
            }

            AtomicFileWin32.ReplaceAtomic(tmpPath, logPath);
        }
        catch
        {
            try
            {
                if (File.Exists(tmpPath))
                {
                    File.Delete(tmpPath);
                }
            }
            catch
            {
                // Best-effort temp cleanup.
            }
        }
    }
}

/// <summary>
/// Versioned JSON settings saved in app data (or ./data in portable mode).
/// </summary>
public sealed class AppSettings
{
    public const int CurrentVersion = 1;

    // Nullable so a missing "version" field (e.g. "{}") fails validation instead of silently defaulting to 1.
    public int? Version { get; set; }
    public string Theme { get; set; } = "system";
    public string Backdrop { get; set; } = "mica";
    public bool UseMacLabels { get; set; }
    public int? WindowWidthDip { get; set; }
    public int? WindowHeightDip { get; set; }
    public bool WindowMaximized { get; set; }

    public static AppSettings CreateDefault() => new() { Version = CurrentVersion };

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
/// Refuses to overwrite an existing settings file if reading it failed temporarily or due to version/corruption.
/// </summary>
public sealed class AppSettingsStore
{
    private const long MaxSettingsFileBytes = 64 * 1024;
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        WriteIndented = true
    };

    private readonly object _writeLock = new();
    private bool _canWriteToDisk = true;

    public AppSettings Load()
    {
        string path = AppStorage.SettingsPath;
        for (int attempt = 0; attempt < 3; attempt++)
        {
            try
            {
                using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
                if (stream.Length > MaxSettingsFileBytes)
                {
                    throw new InvalidDataException($"settings.json exceeds {MaxSettingsFileBytes} bytes ({stream.Length}).");
                }

                using var reader = new StreamReader(stream, Encoding.UTF8);
                string json = reader.ReadToEnd();
                AppSettings? loaded = JsonSerializer.Deserialize<AppSettings>(json, JsonOptions);
                if (loaded is null)
                {
                    throw new InvalidDataException("settings.json parsed as null.");
                }
                if (loaded.Version != AppSettings.CurrentVersion)
                {
                    throw new InvalidDataException(
                        $"Unsupported or missing settings.json version '{loaded.Version}' (expected {AppSettings.CurrentVersion}).");
                }

                loaded.Normalize();
                _canWriteToDisk = true;
                return loaded;
            }
            catch (FileNotFoundException)
            {
                _canWriteToDisk = true;
                return AppSettings.CreateDefault();
            }
            catch (DirectoryNotFoundException)
            {
                _canWriteToDisk = true;
                return AppSettings.CreateDefault();
            }
            catch (IOException ex) when (attempt < 2 && IsTransientSharingError(ex))
            {
                Thread.Sleep(50);
            }
            catch (Exception ex)
            {
                // Never overwrite user data on disk when a read fails (lock, ACL, bad JSON, newer schema).
                _canWriteToDisk = false;
                AppLog.LogError("SettingsLoad", ex, $"Preserving existing {path}");
                return AppSettings.CreateDefault();
            }
        }

        _canWriteToDisk = false;
        return AppSettings.CreateDefault();
    }

    /// <summary>
    /// Queues a serialized background save so UI toggles never stall waiting for disk flush retries.
    /// </summary>
    public void SaveInBackground(AppSettings settings)
    {
        if (!_canWriteToDisk)
        {
            return;
        }
        AppSettings copy = Clone(settings);
        _ = Task.Run(() => Save(copy));
    }

    public void Save(AppSettings settings)
    {
        if (!_canWriteToDisk)
        {
            return;
        }

        string destPath = AppStorage.SettingsPath;
        string? tmpPath = null;

        lock (_writeLock)
        {
            if (!_canWriteToDisk)
            {
                return;
            }

            try
            {
                AppSettings snapshot = Clone(settings);
                snapshot.Version = AppSettings.CurrentVersion;
                snapshot.Normalize();

                string json = JsonSerializer.Serialize(snapshot, JsonOptions);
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

                using (var stream = new FileStream(tmpPath, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                {
                    stream.Write(bytes, 0, bytes.Length);
                    stream.Flush(flushToDisk: true);
                }

                AtomicFileWin32.ReplaceAtomic(tmpPath, destPath);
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
    }

    private static AppSettings Clone(AppSettings source) => new()
    {
        Version = source.Version,
        Theme = source.Theme,
        Backdrop = source.Backdrop,
        UseMacLabels = source.UseMacLabels,
        WindowWidthDip = source.WindowWidthDip,
        WindowHeightDip = source.WindowHeightDip,
        WindowMaximized = source.WindowMaximized
    };

    private static bool IsTransientSharingError(IOException ex)
    {
        int code = ex.HResult & 0xFFFF;
        return code is AtomicFileWin32.ErrorSharingViolation or AtomicFileWin32.ErrorLockViolation;
    }
}
