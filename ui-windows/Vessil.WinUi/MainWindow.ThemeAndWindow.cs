using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace Vessil.WinUi;

public sealed partial class MainWindow
{
    private void ThemeSegment_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressThemeChange || sender is not RadioButton rb || rb.IsChecked != true)
        {
            return;
        }

        string themeKey = rb == ThemeLightSegment
            ? "light"
            : (rb == ThemeDarkSegment ? "dark" : "system");
        ApplyTheme(themeKey, persist: true);
    }

    private void SetThemeUiState(string themeKey)
    {
        _suppressThemeChange = true;
        ThemeSystemSegment.IsChecked = themeKey != "light" && themeKey != "dark";
        ThemeLightSegment.IsChecked = themeKey == "light";
        ThemeDarkSegment.IsChecked = themeKey == "dark";
        _suppressThemeChange = false;
    }

    private void ApplyTheme(string themeKey, bool persist)
    {
        _settings.Theme = themeKey;
        SetThemeUiState(themeKey);
        RootGrid.RequestedTheme = themeKey switch
        {
            "light" => ElementTheme.Light,
            "dark" => ElementTheme.Dark,
            _ => ElementTheme.Default
        };
        SyncSettingsFlyoutTheme();
        SyncNativeWindowTheme();
        if (persist)
        {
            PersistCurrentSettings();
        }
    }

    private void SettingsFlyout_Opening(object sender, object e)
    {
        SetThemeUiState(_settings.Theme);
        SetBackdropUiState(_settings.Backdrop);
        SyncSettingsFlyoutTheme();
    }

    private void SettingsFlyout_Closed(object sender, object e)
    {
        QueueFocusMatrixSinkIfActive();
    }

    private void SyncSettingsFlyoutTheme()
    {
        SettingsFlyoutContent.RequestedTheme = RootGrid.RequestedTheme;
        if (SettingsFlyoutContent.Parent is FrameworkElement presenter)
        {
            presenter.RequestedTheme = RootGrid.RequestedTheme;
        }
    }

    private void SyncNativeWindowTheme()
    {
        bool isDark = RootGrid.ActualTheme switch
        {
            ElementTheme.Dark => true,
            ElementTheme.Light => false,
            _ => IsSystemDarkTheme()
        };

        nint hwnd = WindowNative.GetWindowHandle(this);
        if (hwnd != 0)
        {
            int useDark = isDark ? 1 : 0;
            int hr = DwmSetWindowAttribute(hwnd, DwmwaUseImmersiveDarkMode, ref useDark, sizeof(int));
            if (hr != 0)
            {
                DwmSetWindowAttribute(hwnd, DwmwaUseImmersiveDarkModeFallback, ref useDark, sizeof(int));
            }
        }

        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            AppWindowTitleBar titleBar = AppWindow.TitleBar;
            titleBar.PreferredTheme = _settings.Theme switch
            {
                "light" => TitleBarTheme.Light,
                "dark" => TitleBarTheme.Dark,
                _ => TitleBarTheme.UseDefaultAppMode
            };
            titleBar.ButtonBackgroundColor = Microsoft.UI.Colors.Transparent;
            titleBar.ButtonInactiveBackgroundColor = Microsoft.UI.Colors.Transparent;
        }
    }

    private static bool IsSystemDarkTheme()
    {
        try
        {
            var uiSettings = new UISettings();
            Windows.UI.Color bg = uiSettings.GetColorValue(UIColorType.Background);
            return bg.R + bg.G + bg.B < 384;
        }
        catch
        {
            return false;
        }
    }

    private void BackdropSegment_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressBackdropChange || sender is not RadioButton rb || rb.IsChecked != true)
        {
            return;
        }

        string backdropKey = rb == BackdropMicaAltSegment
            ? "mica_alt"
            : (rb == BackdropAcrylicSegment
                ? "acrylic"
                : (rb == BackdropSolidSegment ? "solid" : "mica"));
        ApplyBackdrop(backdropKey, persist: true);
    }

    private void SetBackdropUiState(string backdropKey)
    {
        _suppressBackdropChange = true;
        BackdropMicaAltSegment.IsChecked = backdropKey == "mica_alt";
        BackdropAcrylicSegment.IsChecked = backdropKey == "acrylic";
        BackdropSolidSegment.IsChecked = backdropKey == "solid";
        BackdropMicaSegment.IsChecked = backdropKey != "mica_alt" && backdropKey != "acrylic" && backdropKey != "solid";
        _suppressBackdropChange = false;
    }

    private void ApplyBackdrop(string backdropKey, bool persist)
    {
        _settings.Backdrop = backdropKey;
        switch (backdropKey)
        {
            case "mica_alt":
                SystemBackdrop = new MicaBackdrop { Kind = MicaKind.BaseAlt };
                SolidBackdropLayer.Visibility = Visibility.Collapsed;
                break;
            case "acrylic":
                SystemBackdrop = new DesktopAcrylicBackdrop();
                SolidBackdropLayer.Visibility = Visibility.Collapsed;
                break;
            case "solid":
                SystemBackdrop = null;
                SolidBackdropLayer.Visibility = Visibility.Visible;
                break;
            default:
                SystemBackdrop = new MicaBackdrop { Kind = MicaKind.Base };
                SolidBackdropLayer.Visibility = Visibility.Collapsed;
                break;
        }

        if (persist)
        {
            PersistCurrentSettings();
        }
    }

    private void PersistCurrentSettings(bool immediate = false)
    {
        _settings.UseMacLabels = IsMacLabelsActive;
        _settings.WindowWidthDip = _lastNormalWidthDip;
        _settings.WindowHeightDip = _lastNormalHeightDip;
        _settings.WindowMaximized = _lastWindowMaximized;
        if (immediate)
        {
            _settingsStore.Save(_settings);
        }
        else
        {
            _settingsStore.SaveInBackground(_settings);
        }
    }

    private async Task RunSmokeTestAsync(string coreVersion)
    {
        try
        {
            if (_currentSnapshot is null)
            {
                throw new InvalidOperationException(_lastLoadError ?? "Virtual keyboard failed to load during smoke test.");
            }

            // Exercise Light -> Dark -> System theme switching to confirm zero crashes or frozen brushes.
            ApplyTheme("light", persist: false);
            await Task.Delay(150);
            ApplyTheme("dark", persist: false);
            await Task.Delay(150);
            ApplyTheme("system", persist: false);
            await Task.Delay(150);

            // Verify Matrix Tester enables and cleanly disables keyboard UI isolation.
            TabMatrixTester.IsChecked = true;
            await Task.Delay(150);
            if (!IsMatrixInputSuppressed || AccessKeyManager.AreKeyTipsEnabled)
            {
                throw new InvalidOperationException("Matrix Tester keyboard isolation did not activate.");
            }

            TabKeymap.IsChecked = true;
            await Task.Delay(100);
            if (IsMatrixInputSuppressed || !AccessKeyManager.AreKeyTipsEnabled)
            {
                throw new InvalidOperationException("Matrix Tester keyboard isolation did not deactivate.");
            }

            // Ensure compact layout option ToggleSwitches are not stretched to WinUI's 154px default MinWidth.
            ToggleSwitch? layoutToggle = LayoutOptionsPanel.Children
                .OfType<Panel>()
                .SelectMany(panel => panel.Children)
                .OfType<ToggleSwitch>()
                .FirstOrDefault();
            if (layoutToggle is null)
            {
                throw new InvalidOperationException("Expected a layout option ToggleSwitch on the Keymap tab in mock mode.");
            }
            if (layoutToggle.MinWidth != 0 || layoutToggle.ActualWidth <= 0 || layoutToggle.ActualWidth >= 120)
            {
                throw new InvalidOperationException(
                    $"Layout option ToggleSwitch width check failed: MinWidth={layoutToggle.MinWidth}, ActualWidth={layoutToggle.ActualWidth:F1}.");
            }

            PersistCurrentSettings(immediate: true);
            WriteSmokeReport(coreVersion, themeCyclesOk: true, error: null);
        }
        catch (Exception ex)
        {
            AppLog.LogError("SmokeTest", ex);
            WriteSmokeReport(coreVersion, themeCyclesOk: false, error: ex.Message);
        }
        finally
        {
            Close();
        }
    }

    private void WriteSmokeReport(string coreVersion, bool themeCyclesOk, string? error)
    {
        if (string.IsNullOrWhiteSpace(_smokeTest?.ReportPath))
        {
            return;
        }

        try
        {
            double ramMb;
            using (Process proc = Process.GetCurrentProcess())
            {
                ramMb = proc.WorkingSet64 / (1024.0 * 1024.0);
            }
            double scalePercent = (_subscribedXamlRoot?.RasterizationScale ?? GetWindowDpiScale()) * 100.0;
            var payload = new
            {
                startupMs = Math.Round(_startupMs, 1),
                ramMb = Math.Round(ramMb, 1),
                scalePercent = Math.Round(scalePercent, 0),
                coreVersion,
                deviceName = _currentSnapshot?.Name ?? "none",
                themeCyclesOk,
                portableMode = AppStorage.IsPortableMode,
                settingsPath = AppStorage.SettingsPath,
                errorLogPath = AppStorage.ErrorLogPath,
                error
            };
            string? dir = Path.GetDirectoryName(_smokeTest.ReportPath);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }
            File.WriteAllText(
                _smokeTest.ReportPath,
                JsonSerializer.Serialize(payload, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch (Exception ex)
        {
            AppLog.LogError("SmokeReport", ex);
        }
    }


    private void ConfigureInitialWindowBounds()
    {
        DisplayArea displayArea;
        double scale;

        if (GetCursorPos(out NativePoint cursorPoint))
        {
            displayArea = DisplayArea.GetFromPoint(
                new PointInt32(cursorPoint.X, cursorPoint.Y),
                DisplayAreaFallback.Primary);
            scale = GetMonitorDpiScale(cursorPoint);
        }
        else
        {
            displayArea = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
            scale = GetWindowDpiScale();
        }

        scale = Math.Max(1.0, scale);
        _lastDisplayId = displayArea.DisplayId.Value;

        int desiredWidthDip = _settings.WindowWidthDip ?? DefaultWidthDip;
        int desiredHeightDip = _settings.WindowHeightDip ?? DefaultHeightDip;

        int maxWorkW = Math.Max(640, displayArea.WorkArea.Width - 48);
        int maxWorkH = Math.Max(480, displayArea.WorkArea.Height - 48);
        int minW = Math.Min((int)Math.Round(MinWidthDip * scale), maxWorkW);
        int minH = Math.Min((int)Math.Round(MinHeightDip * scale), maxWorkH);
        int targetW = Math.Clamp((int)Math.Round(desiredWidthDip * scale), minW, maxWorkW);
        int targetH = Math.Clamp((int)Math.Round(desiredHeightDip * scale), minH, maxWorkH);

        _lastNormalWidthDip = Math.Clamp((int)Math.Round(targetW / scale), MinWidthDip, 4096);
        _lastNormalHeightDip = Math.Clamp((int)Math.Round(targetH / scale), MinHeightDip, 2160);
        _lastWindowMaximized = _settings.WindowMaximized;

        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = minW;
            presenter.PreferredMinimumHeight = minH;
        }

        int x = displayArea.WorkArea.X + (displayArea.WorkArea.Width - targetW) / 2;
        int y = displayArea.WorkArea.Y + (displayArea.WorkArea.Height - targetH) / 2;
        AppWindow.MoveAndResize(new RectInt32(x, y, targetW, targetH));

        if (_settings.WindowMaximized && AppWindow.Presenter is OverlappedPresenter maxPresenter)
        {
            maxPresenter.Maximize();
        }
    }

    private void UpdateTitleBarInsets()
    {
        if (!AppWindowTitleBar.IsCustomizationSupported())
        {
            return;
        }

        double scale = Math.Max(1.0, _subscribedXamlRoot?.RasterizationScale ?? GetWindowDpiScale());
        AppWindowTitleBar titleBar = AppWindow.TitleBar;
        double leftInset = Math.Max(16.0, RoundUpToEven(titleBar.LeftInset / scale));
        double rightInset = Math.Max(140.0, RoundUpToEven(titleBar.RightInset / scale));
        AppTitleBar.Padding = new Thickness(leftInset, 0, rightInset, 0);
    }

    private static double RoundUpToEven(double value)
    {
        int rounded = (int)Math.Ceiling(value);
        return rounded % 2 == 0 ? rounded : rounded + 1;
    }

    private void UpdateMinimumWindowSize()
    {
        if (AppWindow.Presenter is not OverlappedPresenter presenter)
        {
            return;
        }

        DisplayArea displayArea = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
        double scale = _subscribedXamlRoot?.RasterizationScale ?? GetWindowDpiScale();
        scale = Math.Max(1.0, scale);

        int maxWorkW = Math.Max(640, displayArea.WorkArea.Width - 48);
        int maxWorkH = Math.Max(480, displayArea.WorkArea.Height - 48);
        presenter.PreferredMinimumWidth = Math.Min((int)Math.Round(MinWidthDip * scale), maxWorkW);
        presenter.PreferredMinimumHeight = Math.Min((int)Math.Round(MinHeightDip * scale), maxWorkH);
    }

    private double GetMonitorDpiScale(NativePoint cursorPoint)
    {
        nint monitor = MonitorFromPoint(cursorPoint, MonitorDefaultToNearest);
        if (monitor != 0 && GetDpiForMonitor(monitor, MdtEffectiveDpi, out uint dpiX, out _) == 0 && dpiX > 0)
        {
            return dpiX / 96.0;
        }
        return GetWindowDpiScale();
    }

    private double GetWindowDpiScale()
    {
        nint hwnd = WindowNative.GetWindowHandle(this);
        if (hwnd != 0)
        {
            uint dpi = GetDpiForWindow(hwnd);
            if (dpi > 0)
            {
                return dpi / 96.0;
            }
        }
        return 1.0;
    }


    [StructLayout(LayoutKind.Sequential)]
    private struct NativePoint
    {
        public int X;
        public int Y;
    }

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetCursorPos(out NativePoint lpPoint);

    [DllImport("user32.dll")]
    private static extern nint MonitorFromPoint(NativePoint pt, uint dwFlags);

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(nint hwnd);

    [DllImport("shcore.dll")]
    private static extern int GetDpiForMonitor(nint hmonitor, int dpiType, out uint dpiX, out uint dpiY);

    [DllImport("dwmapi.dll", PreserveSig = true)]
    private static extern int DwmSetWindowAttribute(nint hwnd, int attr, ref int attrValue, int attrSize);

}
