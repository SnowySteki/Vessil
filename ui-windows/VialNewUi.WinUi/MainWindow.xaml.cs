using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Text;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Controls;
using VialNewUi.WinUi.Native;
using Windows.Graphics;
using Windows.Storage;
using Windows.Storage.Pickers;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace VialNewUi.WinUi;

/// <summary>
/// Main window for Vessil: device auto-detect, Read-Only Safety toggle,
/// keymap editor, macros, lighting, dynamic entries, QMK settings, matrix tester,
/// atomic .vil backup/restore, Light/Dark theme sync, mixed-DPI polish, and saved settings.
/// </summary>
public sealed partial class MainWindow : Window
{
    private const string MockOptionTag = "__mock__";

    // Window sizes in device-independent pixels (DIPs), scaled by the monitor's DPI.
    private const int DefaultWidthDip = 1360;
    private const int DefaultHeightDip = 900;
    private const int MinWidthDip = 1120;
    private const int MinHeightDip = 720;
    private const uint MonitorDefaultToNearest = 2;
    private const int MdtEffectiveDpi = 0;
    private const int DwmwaUseImmersiveDarkMode = 20;
    private const int DwmwaUseImmersiveDarkModeFallback = 19;

    // Win32 subclass constants used to block system/navigation keys while Matrix Tester is open.
    private const nuint MatrixInputSubclassId = 0x5649414C;
    private const uint WmNcDestroy = 0x0082;
    private const uint WmKeyDown = 0x0100;
    private const uint WmKeyUp = 0x0101;
    private const uint WmChar = 0x0102;
    private const uint WmSysKeyDown = 0x0104;
    private const uint WmSysKeyUp = 0x0105;
    private const uint WmSysChar = 0x0106;
    private const uint WmSysCommand = 0x0112;
    private const uint WmMenuChar = 0x0120;
    private const uint WmDeviceChange = 0x0219;
    private const nuint DbtDevnodesChanged = 0x0007;
    private const nuint ScClose = 0xF060;
    private const nuint ScKeyMenu = 0xF100;
    private const nint MncCloseResult = 1 << 16;
    private const int VkMenu = 0x12;
    private const int VkF4 = 0x73;

    // Responsive keycode palette sizing constants (even pixel numbers).
    private const double PaletteGapPx = 4.0;
    private const double PaletteMinTileWidthPx = 46.0;
    private const double PaletteMinTileHeightPx = 26.0;
    private const double PaletteMaxTileHeightPx = 80.0;
    private const double PaletteFallbackRowHeightPx = 34.0;
    private const double PaletteTargetAspectRatio = 1.85;

    private readonly Stopwatch _startupTimer;
    private readonly SmokeTestOptions? _smokeTest;
    private readonly AppSettingsStore _settingsStore = new();
    private readonly AppSettings _settings;
    private readonly List<DeviceEntry> _deviceEntries = [];
    private readonly Dictionary<int, int> _selectedLayoutOptions = [];
    private readonly SemaphoreSlim _sessionLock = new(1, 1);

    private readonly DispatcherTimer _usbPollTimer;
    private readonly DispatcherTimer _usbDebounceTimer;
    private readonly DispatcherTimer _unlockPollTimer;
    private readonly DispatcherTimer _matrixPollTimer;

    private readonly HashSet<(byte Row, byte Col)> _testedMatrixKeys = [];
    private readonly HashSet<(byte Row, byte Col)> _mockPressedKeys = [];
    private readonly List<Button> _paletteButtons = [];
    private HashSet<string> _lastUsbPaths = [];
    private HashSet<(byte Row, byte Col)> _lastMatrixPressed = [];
    private int _lastMatrixTestedCount = -1;
    private int _totalPhysicalMatrixKeys;
    private int _paletteCols;
    private int _paletteRows;
    private double _paletteFontSize;

    private ulong? _sessionId;
    private long _loadGeneration;
    private bool _isMockSession;
    private bool _isLoading;
    private bool _isUnlocking;
    private bool _isLockBusy;
    private bool _isUsbPolling;
    private bool _isMatrixPolling;
    private bool _isUnlockPollTick;
    private bool _isClosing;
    private string? _lastLoadError;
    private byte _unlockMaxCounter = 1;
    private string? _activeDevicePath;
    private ulong _lastDisplayId;
    private int _lastNormalWidthDip = DefaultWidthDip;
    private int _lastNormalHeightDip = DefaultHeightDip;
    private bool _lastWindowMaximized;

    private KeyboardSnapshotDto? _currentSnapshot;
    private SelectedKeyInfo? _selectedKeyInfo;
    private List<KeycodeCategoryDto> _keycodeCatalog = [];
    private string _activeCategoryId = "basic";
    private int _activeLayer;
    private bool _suppressDeviceChange;
    private bool _suppressReadOnlyChange;
    private bool _initialized;
    private double _startupMs;
    private XamlRoot? _subscribedXamlRoot;
    private bool _isMatrixInputSuppressed;
    private readonly KeyEventHandler _matrixPreviewKeyDownHandler;
    private readonly KeyEventHandler _matrixPreviewKeyUpHandler;
    private readonly KeyEventHandler _matrixKeyDownHandler;
    private readonly KeyEventHandler _matrixKeyUpHandler;
    private SubclassProc? _windowSubclassProc;
    private nint _subclassHwnd;
    private bool _subclassInstalled;

    private bool IsMatrixInputSuppressed => _isMatrixInputSuppressed;

    private void RefreshMatrixInputSuppressedCache()
    {
        _isMatrixInputSuppressed = _initialized
            && !_isClosing
            && MainTabs.SelectedItem == TabMatrixTester
            && !UiDialogGate.IsAnyOpen;
    }

    private void UiDialogGate_Changed(object? sender, EventArgs e)
    {
        RefreshMatrixInputSuppressedCache();
    }

    public MainWindow(Stopwatch startupTimer, SmokeTestOptions? smokeTest = null)
    {
        _startupTimer = startupTimer;
        _smokeTest = smokeTest;
        _settings = _settingsStore.Load();

        InitializeComponent();

        // Populate title bar version dynamically from assembly metadata (single source of truth).
        Version? asmVer = typeof(MainWindow).Assembly.GetName().Version;
        if (asmVer is not null)
        {
            AppVersionBadgeText.Text = $"v{asmVer.Major}.{asmVer.Minor}.{asmVer.Build} · Windows";
        }

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        string iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "Vessil.ico");
        if (File.Exists(iconPath))
        {
            AppWindow.SetIcon(iconPath);
        }
        PortableBadge.Visibility = AppStorage.IsPortableMode ? Visibility.Visible : Visibility.Collapsed;

        // Apply saved preferences before the window is first painted.
        ThemeComboBox.SelectedIndex = ThemeKeyToIndex(_settings.Theme);
        ApplyTheme(_settings.Theme, persist: false);
        BackdropComboBox.SelectedIndex = BackdropKeyToIndex(_settings.Backdrop);
        ApplyBackdrop(_settings.Backdrop, persist: false);
        OsLabelsToggle.IsOn = _settings.UseMacLabels;
        KeyboardCanvas.UseMacLabels = _settings.UseMacLabels;

        ConfigureInitialWindowBounds();
        UpdateTitleBarInsets();
        SyncNativeWindowTheme();

        MatrixCanvas.SetMatrixMode(true);
        MacroEditor.SetKeyCaptureHost(RootGrid);

        _usbPollTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(2500) };
        _usbPollTimer.Tick += UsbPollTimer_Tick;

        _usbDebounceTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) };
        _usbDebounceTimer.Tick += (_, _) =>
        {
            _usbDebounceTimer.Stop();
            UsbPollTimer_Tick(null, EventArgs.Empty);
        };

        _unlockPollTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(150) };
        _unlockPollTimer.Tick += UnlockPollTimer_Tick;

        _matrixPollTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(50) };
        _matrixPollTimer.Tick += MatrixPollTimer_Tick;

        UiDialogGate.Changed += UiDialogGate_Changed;
        AppWindow.Changed += AppWindow_Changed;
        RootGrid.ActualThemeChanged += RootGrid_ActualThemeChanged;
        RootGrid.Loaded += RootGrid_Loaded;
        Closed += MainWindow_Closed;

        // Defense-in-depth keyboard shield so Tab, Alt, F10, arrows, and other keys
        // cannot interact with the UI while the Matrix Tester tab is active.
        _matrixPreviewKeyDownHandler = RootGrid_SuppressMatrixKey;
        _matrixPreviewKeyUpHandler = RootGrid_SuppressMatrixKey;
        _matrixKeyDownHandler = RootGrid_SuppressMatrixKey;
        _matrixKeyUpHandler = RootGrid_SuppressMatrixKey;
        RootGrid.AddHandler(UIElement.PreviewKeyDownEvent, _matrixPreviewKeyDownHandler, handledEventsToo: true);
        RootGrid.AddHandler(UIElement.PreviewKeyUpEvent, _matrixPreviewKeyUpHandler, handledEventsToo: true);
        RootGrid.AddHandler(UIElement.KeyDownEvent, _matrixKeyDownHandler, handledEventsToo: true);
        RootGrid.AddHandler(UIElement.KeyUpEvent, _matrixKeyUpHandler, handledEventsToo: true);
        RootGrid.CharacterReceived += RootGrid_CharacterReceived;
        RootGrid.ProcessKeyboardAccelerators += RootGrid_ProcessKeyboardAccelerators;
        RootGrid.ContextRequested += RootGrid_ContextRequested;
        FocusManager.GettingFocus += FocusManager_GettingFocus;
        Activated += MainWindow_Activated;
        InstallWindowSubclass();
    }

    private async void RootGrid_Loaded(object sender, RoutedEventArgs e)
    {
        if (_initialized || _isClosing)
        {
            return;
        }
        _initialized = true;

        _startupMs = _startupTimer.Elapsed.TotalMilliseconds;
        _startupTimer.Stop();

        if (RootGrid.XamlRoot is not null)
        {
            _subscribedXamlRoot = RootGrid.XamlRoot;
            _subscribedXamlRoot.Changed += XamlRoot_Changed;
        }

        UpdateMinimumWindowSize();
        UpdateTitleBarInsets();
        SyncNativeWindowTheme();
        UpdatePerfHud();

        string coreVersion;
        try
        {
            coreVersion = await Task.Run(VialCoreClient.GetVersion);
            if (_isClosing)
            {
                return;
            }
            CoreVersionText.Text = $"vial_core v{coreVersion}";
        }
        catch (Exception ex)
        {
            AppLog.LogError("LoadCore", ex, "Could not load vial_core.dll");
            CoreVersionText.Text = "vial_core unavailable";
            ShowError($"Could not load vial_core.dll: {ex.Message}");
            if (_smokeTest is not null)
            {
                WriteSmokeReport(coreVersion: "unavailable", themeCyclesOk: false, error: ex.Message);
                Close();
            }
            return;
        }

        if (_smokeTest is not null)
        {
            // Automated smoke test always uses the virtual keyboard and never touches real hardware.
            await RefreshDevicesAsync(autoSelectHardware: false);
            if (_isClosing)
            {
                return;
            }
            await RunSmokeTestAsync(coreVersion);
            return;
        }

        await RefreshDevicesAsync(autoSelectHardware: true);
        if (!_isClosing)
        {
            _usbPollTimer.Start();
        }
    }

    private void MainWindow_Closed(object sender, WindowEventArgs args)
    {
        if (_isClosing)
        {
            return;
        }
        _isClosing = true;

        PersistCurrentSettings(immediate: true);

        AccessKeyManager.AreKeyTipsEnabled = true;
        UninstallWindowSubclass();
        RootGrid.RemoveHandler(UIElement.PreviewKeyDownEvent, _matrixPreviewKeyDownHandler);
        RootGrid.RemoveHandler(UIElement.PreviewKeyUpEvent, _matrixPreviewKeyUpHandler);
        RootGrid.RemoveHandler(UIElement.KeyDownEvent, _matrixKeyDownHandler);
        RootGrid.RemoveHandler(UIElement.KeyUpEvent, _matrixKeyUpHandler);
        RootGrid.CharacterReceived -= RootGrid_CharacterReceived;
        RootGrid.ProcessKeyboardAccelerators -= RootGrid_ProcessKeyboardAccelerators;
        RootGrid.ContextRequested -= RootGrid_ContextRequested;
        FocusManager.GettingFocus -= FocusManager_GettingFocus;
        Activated -= MainWindow_Activated;

        _usbPollTimer.Stop();
        _usbDebounceTimer.Stop();
        _unlockPollTimer.Stop();
        _matrixPollTimer.Stop();
        MacroEditor.StopRecordingIfActive();
        UiDialogGate.Changed -= UiDialogGate_Changed;
        _usbPollTimer.Tick -= UsbPollTimer_Tick;
        _unlockPollTimer.Tick -= UnlockPollTimer_Tick;
        _matrixPollTimer.Tick -= MatrixPollTimer_Tick;

        AppWindow.Changed -= AppWindow_Changed;
        RootGrid.ActualThemeChanged -= RootGrid_ActualThemeChanged;
        RootGrid.Loaded -= RootGrid_Loaded;
        if (_subscribedXamlRoot is not null)
        {
            _subscribedXamlRoot.Changed -= XamlRoot_Changed;
            _subscribedXamlRoot = null;
        }

        _sessionId = null;
        RefreshMatrixInputSuppressedCache();
        try
        {
            // Never stall the UI thread indefinitely waiting on a hung USB HID device during close.
            Task.Run(VialCoreClient.CloseAllSessions).Wait(TimeSpan.FromMilliseconds(500));
        }
        catch
        {
            // AppDomain.ProcessExit performs a final best-effort cleanup.
        }
    }

    private void RootGrid_ActualThemeChanged(FrameworkElement sender, object args)
    {
        if (!_isClosing)
        {
            SyncNativeWindowTheme();
        }
    }

    private void AppWindow_Changed(AppWindow sender, AppWindowChangedEventArgs args)
    {
        if (_isClosing || (!args.DidPositionChange && !args.DidSizeChange))
        {
            return;
        }

        DisplayArea displayArea = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
        if (displayArea.DisplayId.Value != _lastDisplayId)
        {
            _lastDisplayId = displayArea.DisplayId.Value;
            UpdateMinimumWindowSize();
            UpdateTitleBarInsets();
            UpdatePerfHud();
        }

        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            _lastWindowMaximized = presenter.State == OverlappedPresenterState.Maximized;
            if (presenter.State == OverlappedPresenterState.Restored)
            {
                double scale = Math.Max(1.0, _subscribedXamlRoot?.RasterizationScale ?? GetWindowDpiScale());
                _lastNormalWidthDip = Math.Clamp((int)Math.Round(AppWindow.Size.Width / scale), MinWidthDip, 4096);
                _lastNormalHeightDip = Math.Clamp((int)Math.Round(AppWindow.Size.Height / scale), MinHeightDip, 2160);
            }
        }
    }

    private void XamlRoot_Changed(XamlRoot sender, XamlRootChangedEventArgs args)
    {
        if (_isClosing)
        {
            return;
        }
        UpdateMinimumWindowSize();
        UpdateTitleBarInsets();
        UpdatePerfHud();
    }

    private bool IsReadOnlyActive => ReadOnlyToggle.IsOn;

    private void UpdateSafetyUi()
    {
        bool readOnly = IsReadOnlyActive;
        bool hasSession = _sessionId.HasValue && _currentSnapshot is not null;

        bool isSideloaded = _currentSnapshot?.IsSideloaded == true;
        bool canLockOrUnlock = hasSession && !readOnly && !isSideloaded && !_isUnlocking && !_isLockBusy;
        LockActionButton.IsEnabled = canLockOrUnlock;
        MatrixUnlockButton.IsEnabled = canLockOrUnlock;
        MacroEditor.SetUnlockBusy(_isUnlocking || _isLockBusy);

        string lockTip = !hasSession
            ? "Connect or select a keyboard first."
            : (isSideloaded
                ? "VIA sideloaded keyboards do not have a Vial security lock."
                : (readOnly
                    ? "Turn off Read-Only Safety to unlock or lock this keyboard."
                    : (_currentSnapshot!.Unlocked ? "Re-lock the keyboard." : "Start the Vial security unlock sequence.")));
        ToolTipService.SetToolTip(LockActionTooltipWrapper, lockTip);
        ToolTipService.SetToolTip(MatrixUnlockTooltipWrapper, lockTip);

        SaveVilButton.IsEnabled = hasSession;
        LoadVilButton.IsEnabled = hasSession && !readOnly;
        ToolTipService.SetToolTip(
            LoadVilTooltipWrapper,
            !hasSession
                ? "Connect or select a keyboard first."
                : (readOnly
                    ? "Turn off Read-Only Safety to restore a .vil backup."
                    : "Load a .vil backup file and apply changed keys."));

        AnyKeyButton.IsEnabled = hasSession;
        MacroEditor.SetReadOnly(readOnly);
        LightingEditor.SetReadOnly(readOnly);
        DynamicEntriesView.SetReadOnly(readOnly);
        QmkSettingsView.SetReadOnly(readOnly);
        UpdateLockBadge();
    }

    private void UpdateLockBadge()
    {
        if (_currentSnapshot is null)
        {
            LockActionButton.Content = "—";
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(false);
            return;
        }

        if (_currentSnapshot.IsSideloaded)
        {
            LockActionButton.Content = "VIA · Unlocked";
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(true);
        }
        else if (_currentSnapshot.Unlocked)
        {
            LockActionButton.Content = "Unlocked · Lock";
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(true);
        }
        else if (_isUnlocking || _currentSnapshot.UnlockInProgress)
        {
            LockActionButton.Content = "Unlocking…";
            MatrixLockedBanner.Visibility = Visibility.Visible;
            MacroEditor.SetUnlocked(false);
        }
        else
        {
            LockActionButton.Content = "Locked · Unlock";
            MatrixLockedBanner.Visibility = Visibility.Visible;
            MacroEditor.SetUnlocked(false);
        }
    }

    private async void ReadOnlyToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressReadOnlyChange)
        {
            return;
        }

        bool nextReadOnly = IsReadOnlyActive;
        if (nextReadOnly)
        {
            StopUnlockPolling(clearHighlights: true);
        }

        if (_sessionId.HasValue)
        {
            ulong expectedSid = _sessionId.Value;
            try
            {
                await _sessionLock.WaitAsync();
                try
                {
                    if (_sessionId == expectedSid)
                    {
                        await Task.Run(() => VialCoreClient.SetReadOnly(expectedSid, nextReadOnly));
                        if (_currentSnapshot is not null)
                        {
                            _currentSnapshot.ReadOnly = nextReadOnly;
                        }
                    }
                }
                finally
                {
                    _sessionLock.Release();
                }
            }
            catch (Exception ex)
            {
                _suppressReadOnlyChange = true;
                ReadOnlyToggle.IsOn = !nextReadOnly;
                _suppressReadOnlyChange = false;
                StatusText.Text = $"Could not update Read-Only Safety: {ex.Message}";
                UpdateSafetyUi();
                QueueFocusMatrixSinkIfActive();
                return;
            }
        }

        UpdateSafetyUi();
        StatusText.Text = IsReadOnlyActive
            ? "Read-Only Safety is ON — edits, unlocks, and .vil restores are blocked."
            : (_isMockSession
                ? "Editing enabled on Virtual Test Keyboard."
                : "Editing enabled on connected keyboard. Clicks on keycodes write immediately.");
        QueueFocusMatrixSinkIfActive();
    }

    private async void RefreshButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            await RefreshDevicesAsync(autoSelectHardware: false);
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private async Task RefreshDevicesAsync(bool autoSelectHardware)
    {
        SetLoading(true, "Scanning USB keyboards...");
        HideError();

        List<DeviceInfoDto> usbDevices;
        try
        {
            usbDevices = await Task.Run(VialCoreClient.ListDevices);
        }
        catch (Exception ex)
        {
            usbDevices = [];
            if (!_isClosing)
            {
                StatusText.Text = $"USB scan error: {ex.Message}";
            }
        }

        if (_isClosing)
        {
            return;
        }

        _lastUsbPaths = usbDevices.Select(d => d.Path).ToHashSet(StringComparer.Ordinal);
        RebuildDeviceCombo(usbDevices, autoSelectHardware ? null : _activeDevicePath, autoSelectHardware);
        await LoadSelectedDeviceAsync();
    }

    private void RebuildDeviceCombo(
        List<DeviceInfoDto> usbDevices,
        string? preservePath,
        bool autoSelectFirstVial)
    {
        _suppressDeviceChange = true;
        _deviceEntries.Clear();
        DeviceComboBox.Items.Clear();

        foreach (DeviceInfoDto dev in usbDevices)
        {
            _deviceEntries.Add(new DeviceEntry(dev.DisplayName, dev.Path));
            DeviceComboBox.Items.Add(dev.DisplayName);
        }

        _deviceEntries.Add(new DeviceEntry("Virtual Test Keyboard (Mock)", MockOptionTag));
        DeviceComboBox.Items.Add("Virtual Test Keyboard (Mock)");

        int targetIndex = _deviceEntries.Count - 1;
        if (!string.IsNullOrEmpty(preservePath))
        {
            int match = _deviceEntries.FindIndex(d => d.Path == preservePath);
            if (match >= 0)
            {
                targetIndex = match;
            }
        }
        else if (autoSelectFirstVial && usbDevices.Count > 0)
        {
            int firstVial = usbDevices.FindIndex(d => d.IsVial && !d.IsBootloader);
            if (firstVial >= 0)
            {
                targetIndex = firstVial;
            }
        }

        DeviceComboBox.SelectedIndex = targetIndex;
        _suppressDeviceChange = false;
    }

    private async void UsbPollTimer_Tick(object? sender, object e)
    {
        if (_isClosing || !_initialized || _isLoading || _isUnlocking || _isUsbPolling || _isMatrixPolling || UiDialogGate.IsAnyOpen)
        {
            return;
        }

        _isUsbPolling = true;
        try
        {
            List<DeviceInfoDto> usbDevices = await Task.Run(VialCoreClient.ListDevices);
            if (_isClosing)
            {
                return;
            }
            HashSet<string> currentPaths = usbDevices.Select(d => d.Path).ToHashSet(StringComparer.Ordinal);
            if (currentPaths.SetEquals(_lastUsbPaths))
            {
                return;
            }

            bool hadNewDevice = currentPaths.Any(p => !_lastUsbPaths.Contains(p));
            bool activeRemoved = !_isMockSession
                && !string.IsNullOrEmpty(_activeDevicePath)
                && !currentPaths.Contains(_activeDevicePath);

            _lastUsbPaths = currentPaths;

            if (activeRemoved)
            {
                StopUnlockPolling(clearHighlights: true);
                StopMatrixPolling();
                RebuildDeviceCombo(usbDevices, MockOptionTag, autoSelectFirstVial: false);
                await LoadSelectedDeviceAsync();
                StatusText.Text = "Keyboard disconnected — switched to Virtual Test Keyboard.";
                return;
            }

            RebuildDeviceCombo(usbDevices, _activeDevicePath, autoSelectFirstVial: false);
            if (hadNewDevice && _isMockSession)
            {
                StatusText.Text = "New keyboard detected — select it from the Keyboard menu.";
            }
        }
        catch
        {
            // Ignore transient background scan errors.
        }
        finally
        {
            _isUsbPolling = false;
        }
    }

    private async void DeviceComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressDeviceChange || !_initialized)
        {
            return;
        }
        await LoadSelectedDeviceAsync();
    }

    private async Task LoadSelectedDeviceAsync(string? sideloadJsonPath = null)
    {
        int idx = DeviceComboBox.SelectedIndex;
        if (idx < 0 || idx >= _deviceEntries.Count || _isClosing)
        {
            return;
        }

        long myGeneration = Interlocked.Increment(ref _loadGeneration);
        StopUnlockPolling(clearHighlights: true);
        StopMatrixPolling();

        DeviceEntry entry = _deviceEntries[idx];
        bool isMock = entry.Path == MockOptionTag;

        SetLoading(true, isMock ? "Loading virtual keyboard..." : $"Opening {entry.Label}...");
        HideError();

        ulong? oldSessionId = _sessionId;
        _sessionId = null;
        _currentSnapshot = null;
        _selectedKeyInfo = null;
        MacroEditor.ClearSession();
        LightingEditor.ClearSession();
        DynamicEntriesView.ClearSession();
        QmkSettingsView.ClearSession();
        UpdateSafetyUi();

        SessionOpenResultDto? opened = null;
        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                if (oldSessionId.HasValue)
                {
                    await Task.Run(() => VialCoreClient.CloseSession(oldSessionId.Value));
                }

                if (_isClosing || myGeneration != Volatile.Read(ref _loadGeneration))
                {
                    return;
                }

                if (!string.IsNullOrEmpty(sideloadJsonPath))
                {
                    opened = isMock
                        ? await Task.Run(() => VialCoreClient.OpenMockSideload(sideloadJsonPath))
                        : await Task.Run(() => VialCoreClient.OpenDeviceSideload(entry.Path, sideloadJsonPath));
                }
                else
                {
                    opened = isMock
                        ? await Task.Run(VialCoreClient.OpenMock)
                        : await Task.Run(() => VialCoreClient.OpenDevice(entry.Path));
                }
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || myGeneration != Volatile.Read(ref _loadGeneration))
            {
                if (opened is not null)
                {
                    ulong staleSid = opened.SessionId;
                    opened = null;
                    _ = Task.Run(() => VialCoreClient.CloseSession(staleSid));
                }
                return;
            }

            SessionOpenResultDto activeOpened = opened;
            opened = null;

            _lastLoadError = null;
            _sessionId = activeOpened.SessionId;
            _isMockSession = isMock;
            _activeDevicePath = entry.Path;
            _currentSnapshot = activeOpened.Snapshot;
            _totalPhysicalMatrixKeys = activeOpened.Snapshot.Keys.Count(
                k => !k.IsDecal && k.Row.HasValue && k.Col.HasValue && !k.EncoderIndex.HasValue);
            _activeLayer = 0;
            _selectedKeyInfo = null;
            _testedMatrixKeys.Clear();
            _mockPressedKeys.Clear();
            _lastMatrixPressed.Clear();
            _lastMatrixTestedCount = -1;

            // Sync Read-Only toggle from Rust's authoritative state (ON for real USB, OFF for virtual).
            _suppressReadOnlyChange = true;
            ReadOnlyToggle.IsOn = activeOpened.ReadOnly;
            _suppressReadOnlyChange = false;

            InitLayoutOptionValues(activeOpened.Snapshot);
            BuildLayerButtons(activeOpened.Snapshot.Layers);
            BuildLayoutOptionsUi(activeOpened.Snapshot);

            List<KeycodeCategoryDto> loadedCatalog = await Task.Run(() => VialCoreClient.GetKeycodeCatalogFull(
                activeOpened.Snapshot.Layers,
                activeOpened.Snapshot.MacroCount,
                activeOpened.Snapshot.TapDanceCount,
                activeOpened.Snapshot.EffectiveKeycodeProtocol));

            if (_isClosing || myGeneration != Volatile.Read(ref _loadGeneration))
            {
                return;
            }

            _keycodeCatalog = loadedCatalog;
            if (_keycodeCatalog.Count > 0 && !_keycodeCatalog.Any(c => c.Id == _activeCategoryId))
            {
                _activeCategoryId = _keycodeCatalog[0].Id;
            }
            BuildCategoryButtons();
            RefreshPaletteItems();

            MacroEditor.SetSession(
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _keycodeCatalog,
                _sessionLock,
                IsReadOnlyActive,
                OsLabelsToggle.IsOn);

            LightingEditor.SetSession(
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _sessionLock,
                IsReadOnlyActive);

            DynamicEntriesView.SetSession(
                CurrentDynamicKind(),
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _keycodeCatalog,
                _sessionLock,
                IsReadOnlyActive,
                OsLabelsToggle.IsOn);

            QmkSettingsView.SetSession(
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _sessionLock,
                IsReadOnlyActive);

            KeyboardMetaText.Text = activeOpened.Snapshot.IsSideloaded
                ? $"{activeOpened.Snapshot.Name} · {activeOpened.Snapshot.Rows}×{activeOpened.Snapshot.Cols} · VIA v{activeOpened.Snapshot.ViaProtocol} · Sideloaded JSON"
                : $"{activeOpened.Snapshot.Name} · {activeOpened.Snapshot.Rows}×{activeOpened.Snapshot.Cols} · VIA v{activeOpened.Snapshot.ViaProtocol} / Vial v{activeOpened.Snapshot.VialProtocol}";
            SelectedKeyTitle.Text = "Click any key or rotary encoder above to select it.";
            SelectedKeySubtitle.Text = string.Empty;

            KeyboardCanvas.SetKeyboard(activeOpened.Snapshot, _activeLayer, _selectedLayoutOptions);
            MatrixCanvas.SetKeyboard(activeOpened.Snapshot, 0, _selectedLayoutOptions);
            MatrixCanvas.UpdateMatrixState(null, _testedMatrixKeys);
            MatrixMockHintText.Visibility = isMock ? Visibility.Visible : Visibility.Collapsed;
            UpdateMatrixTestedCounter();

            UpdateSafetyUi();
            SyncMatrixPollingState();

            StatusText.Text = !string.IsNullOrEmpty(sideloadJsonPath)
                ? $"Sideloaded VIA JSON for {activeOpened.Snapshot.Name}" + (isMock ? " (virtual mode)." : " with Read-Only Safety ON.")
                : (isMock
                    ? "Loaded virtual keyboard (safe offline mode — editing enabled)."
                    : $"Loaded {activeOpened.Snapshot.Name} with Read-Only Safety ON.");
        }
        catch (Exception ex)
        {
            if (opened is not null)
            {
                ulong staleSid = opened.SessionId;
                _ = Task.Run(() => VialCoreClient.CloseSession(staleSid));
            }
            if (_isClosing || myGeneration != Volatile.Read(ref _loadGeneration))
            {
                return;
            }
            _lastLoadError = ex.Message;
            AppLog.LogError("LoadDevice", ex, entry.Label);
            _currentSnapshot = null;
            _selectedKeyInfo = null;
            KeyboardCanvas.SetKeyboard(null, 0, []);
            MatrixCanvas.SetKeyboard(null, 0, []);
            MacroEditor.ClearSession();
            LightingEditor.ClearSession();
            DynamicEntriesView.ClearSession();
            QmkSettingsView.ClearSession();
            UpdateSafetyUi();
            ShowError($"Could not open keyboard: {ex.Message}");
            StatusText.Text = "Failed to open selected keyboard.";
        }
        finally
        {
            if (!_isClosing && myGeneration == Volatile.Read(ref _loadGeneration))
            {
                SetLoading(false, string.Empty);
                UpdatePerfHud();
            }
        }
    }

    private void InitLayoutOptionValues(KeyboardSnapshotDto snapshot)
    {
        _selectedLayoutOptions.Clear();
        for (int i = 0; i < snapshot.LayoutOptions.Count; i++)
        {
            LayoutOptionDto opt = snapshot.LayoutOptions[i];
            int choice = i < snapshot.LayoutOptionValues.Count
                ? (int)snapshot.LayoutOptionValues[i]
                : 0;
            _selectedLayoutOptions[opt.Index] = Math.Clamp(choice, 0, Math.Max(0, opt.Choices.Count - 1));
        }
    }

    private List<uint> CollectLayoutOptionValues(KeyboardSnapshotDto snapshot)
    {
        var values = new List<uint>(snapshot.LayoutOptions.Count);
        foreach (LayoutOptionDto opt in snapshot.LayoutOptions)
        {
            values.Add((uint)Math.Max(0, _selectedLayoutOptions.GetValueOrDefault(opt.Index, 0)));
        }
        return values;
    }

    private void BuildLayerButtons(int layerCount)
    {
        LayerButtonsPanel.Children.Clear();
        for (int layer = 0; layer < layerCount; layer++)
        {
            int capturedLayer = layer;
            var button = new ToggleButton
            {
                Content = layer.ToString(),
                IsChecked = layer == _activeLayer,
                MinWidth = 36,
                Padding = new Thickness(8, 4, 8, 4)
            };
            ToolTipService.SetToolTip(button, $"Show Layer {layer}");
            button.Click += (_, _) => SelectLayer(capturedLayer);
            LayerButtonsPanel.Children.Add(button);
        }
    }

    private void SelectLayer(int layer)
    {
        _activeLayer = layer;
        for (int i = 0; i < LayerButtonsPanel.Children.Count; i++)
        {
            if (LayerButtonsPanel.Children[i] is ToggleButton tb)
            {
                tb.IsChecked = i == layer;
            }
        }
        KeyboardCanvas.SetLayer(layer);
    }

    private void BuildLayoutOptionsUi(KeyboardSnapshotDto snapshot)
    {
        LayoutOptionsPanel.Children.Clear();
        if (snapshot.LayoutOptions.Count == 0)
        {
            LayoutOptionsCard.Visibility = Visibility.Collapsed;
            return;
        }

        LayoutOptionsCard.Visibility = Visibility.Visible;
        foreach (LayoutOptionDto opt in snapshot.LayoutOptions)
        {
            int optIndex = opt.Index;
            int currentValue = _selectedLayoutOptions.GetValueOrDefault(optIndex, 0);

            if (opt.Choices.Count <= 2)
            {
                var toggle = new ToggleSwitch
                {
                    Header = opt.Name,
                    IsOn = currentValue == 1,
                    OnContent = opt.Choices.Count > 1 ? opt.Choices[1] : "On",
                    OffContent = opt.Choices.Count > 0 ? opt.Choices[0] : "Off",
                    MinWidth = 120
                };
                toggle.Toggled += async (_, _) =>
                {
                    _selectedLayoutOptions[optIndex] = toggle.IsOn ? 1 : 0;
                    KeyboardCanvas.SetLayoutOptions(_selectedLayoutOptions);
                    MatrixCanvas.SetLayoutOptions(_selectedLayoutOptions);
                    await PersistLayoutOptionsIfEditableAsync();
                };
                LayoutOptionsPanel.Children.Add(toggle);
            }
            else
            {
                var stack = new StackPanel { Spacing = 4 };
                stack.Children.Add(new TextBlock
                {
                    Text = opt.Name,
                    FontSize = 10,
                    Style = ThemeStyles.Get("SecondaryTextStyle")
                });
                var combo = new ComboBox { MinWidth = 140 };
                foreach (string choice in opt.Choices)
                {
                    combo.Items.Add(choice);
                }
                combo.SelectedIndex = Math.Clamp(currentValue, 0, Math.Max(0, opt.Choices.Count - 1));
                combo.SelectionChanged += async (_, _) =>
                {
                    if (combo.SelectedIndex >= 0)
                    {
                        _selectedLayoutOptions[optIndex] = combo.SelectedIndex;
                        KeyboardCanvas.SetLayoutOptions(_selectedLayoutOptions);
                        MatrixCanvas.SetLayoutOptions(_selectedLayoutOptions);
                        await PersistLayoutOptionsIfEditableAsync();
                    }
                };
                stack.Children.Add(combo);
                LayoutOptionsPanel.Children.Add(stack);
            }
        }
    }

    private async Task PersistLayoutOptionsIfEditableAsync()
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Layout preview updated locally (Read-Only Safety is ON — not sent to keyboard).";
            return;
        }

        ulong sid = _sessionId.Value;
        List<uint> values = CollectLayoutOptionValues(_currentSnapshot);

        try
        {
            uint packed;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                packed = await Task.Run(() => VialCoreClient.SetLayoutOptionValues(sid, values));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_sessionId == sid && _currentSnapshot is not null)
            {
                _currentSnapshot.LayoutOptionsValue = packed;
                _currentSnapshot.LayoutOptionValues = values;
                StatusText.Text = $"Saved layout options (0x{packed:X}).";
            }
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not save layout options: {ex.Message}";
        }
    }

    private void BuildCategoryButtons()
    {
        CategoryButtonsPanel.Children.Clear();
        foreach (KeycodeCategoryDto cat in _keycodeCatalog)
        {
            string catId = cat.Id;
            var btn = new ToggleButton
            {
                Content = cat.Name,
                IsChecked = catId == _activeCategoryId,
                Padding = new Thickness(10, 4, 10, 4),
                Tag = catId
            };
            btn.Click += (_, _) =>
            {
                _activeCategoryId = catId;
                foreach (UIElement child in CategoryButtonsPanel.Children)
                {
                    if (child is ToggleButton tb)
                    {
                        tb.IsChecked = (tb.Tag as string) == catId;
                    }
                }
                RefreshPaletteItems();
            };
            CategoryButtonsPanel.Children.Add(btn);
        }
    }

    private void RefreshPaletteItems()
    {
        bool useMac = OsLabelsToggle.IsOn;
        string query = (PaletteSearchBox.Text ?? string.Empty).Trim();

        IEnumerable<KeycodeEntryDto> source;
        if (!string.IsNullOrEmpty(query))
        {
            source = _keycodeCatalog
                .SelectMany(c => c.Keycodes)
                .Where(k => MatchesQuery(k, query, useMac));
        }
        else
        {
            source = _keycodeCatalog
                .FirstOrDefault(c => c.Id == _activeCategoryId)?.Keycodes ?? [];
        }

        List<PaletteKeyItem> items = source
            .Select(k =>
            {
                string display = k.GetDisplayLabel(useMac);
                return new PaletteKeyItem(
                    display,
                    k.QmkId,
                    $"{k.QmkId} (0x{k.Code:X4})",
                    k.Code);
            })
            .ToList();

        // Build one stretched button per keycode so resizing only rearranges columns/rows.
        PaletteKeyGrid.Children.Clear();
        _paletteButtons.Clear();

        foreach (PaletteKeyItem item in items)
        {
            var labelBlock = new TextBlock
            {
                Text = item.DisplayLabel,
                FontSize = 12,
                FontWeight = FontWeights.SemiBold,
                TextTrimming = TextTrimming.CharacterEllipsis,
                TextAlignment = TextAlignment.Center
            };

            var button = new Button
            {
                HorizontalAlignment = HorizontalAlignment.Stretch,
                VerticalAlignment = VerticalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Center,
                VerticalContentAlignment = VerticalAlignment.Center,
                MinWidth = 0,
                MinHeight = 0,
                Padding = new Thickness(4, 2, 4, 2),
                CornerRadius = new CornerRadius(6),
                Tag = item,
                Content = labelBlock
            };

            ToolTipService.SetToolTip(button, item.Tooltip);
            button.Click += PaletteKeyButton_Click;
            _paletteButtons.Add(button);
            PaletteKeyGrid.Children.Add(button);
        }

        LayoutPaletteGrid(forceRelayout: true);
    }

    private void PaletteScrollViewer_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        LayoutPaletteGrid(forceRelayout: false);
    }

    private void LayoutPaletteGrid(bool forceRelayout)
    {
        double availW = PaletteScrollViewer.ActualWidth;
        double availH = PaletteScrollViewer.ActualHeight;
        if (availW < 60 || availH < 30)
        {
            return;
        }

        int count = _paletteButtons.Count;
        if (count == 0)
        {
            PaletteKeyGrid.ColumnDefinitions.Clear();
            PaletteKeyGrid.RowDefinitions.Clear();
            _paletteCols = 0;
            _paletteRows = 0;
            return;
        }

        // Choose the column/row count that fits every keycode without scrolling and keeps natural keycap proportions.
        int bestCols = 0;
        int bestRows = 0;
        double bestScore = double.MaxValue;

        for (int c = 1; c <= count; c++)
        {
            int r = (count + c - 1) / c;
            double candW = (availW - (c - 1) * PaletteGapPx) / c;
            double candH = Math.Min(PaletteMaxTileHeightPx, (availH - (r - 1) * PaletteGapPx) / r);
            if (candW < PaletteMinTileWidthPx || candH < PaletteMinTileHeightPx)
            {
                continue;
            }

            double aspect = candW / candH;
            double score = Math.Abs(Math.Log(aspect / PaletteTargetAspectRatio))
                + 0.08 * ((c * r - count) / (double)c);
            if (score < bestScore)
            {
                bestScore = score;
                bestCols = c;
                bestRows = r;
            }
        }

        if (bestCols == 0)
        {
            // Fallback only for very broad searches (e.g., 150+ matches at once).
            bestCols = Math.Max(1, (int)Math.Floor((availW + PaletteGapPx) / (68.0 + PaletteGapPx)));
            bestRows = (count + bestCols - 1) / bestCols;
        }

        int displayCols = count < 4 ? Math.Max(bestCols, 4) : bestCols;

        double minNeededH = bestRows * PaletteMinTileHeightPx + (bestRows - 1) * PaletteGapPx;
        bool fitsWithoutScroll = minNeededH <= availH + 0.5;
        double gridHeight;
        if (fitsWithoutScroll)
        {
            PaletteScrollViewer.VerticalScrollBarVisibility = ScrollBarVisibility.Disabled;
            double maxGridH = bestRows * PaletteMaxTileHeightPx + (bestRows - 1) * PaletteGapPx;
            gridHeight = Math.Max(PaletteMinTileHeightPx, Math.Min(availH, maxGridH));
        }
        else
        {
            PaletteScrollViewer.VerticalScrollBarVisibility = ScrollBarVisibility.Auto;
            gridHeight = bestRows * PaletteFallbackRowHeightPx + (bestRows - 1) * PaletteGapPx;
        }
        PaletteKeyGrid.Height = gridHeight;

        double tileW = (availW - (displayCols - 1) * PaletteGapPx) / displayCols;
        double tileH = (gridHeight - (bestRows - 1) * PaletteGapPx) / bestRows;
        double fontSize = (tileH < 34 || tileW < 62)
            ? 10.0
            : ((tileH >= 46 && tileW >= 80) ? 14.0 : 12.0);

        if (forceRelayout || displayCols != _paletteCols || bestRows != _paletteRows)
        {
            PaletteKeyGrid.ColumnDefinitions.Clear();
            for (int c = 0; c < displayCols; c++)
            {
                PaletteKeyGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            }

            PaletteKeyGrid.RowDefinitions.Clear();
            for (int r = 0; r < bestRows; r++)
            {
                PaletteKeyGrid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            }

            for (int i = 0; i < count; i++)
            {
                Button btn = _paletteButtons[i];
                Grid.SetRow(btn, i / displayCols);
                Grid.SetColumn(btn, i % displayCols);
            }

            _paletteCols = displayCols;
            _paletteRows = bestRows;
        }

        if (forceRelayout || Math.Abs(fontSize - _paletteFontSize) > 0.1)
        {
            foreach (Button btn in _paletteButtons)
            {
                if (btn.Content is TextBlock tb)
                {
                    int len = tb.Text?.Length ?? 0;
                    tb.FontSize = len >= 5
                        ? Math.Min(fontSize, tileW < 76 ? 10.0 : 12.0)
                        : fontSize;
                }
            }
            _paletteFontSize = fontSize;
        }
    }

    private static bool MatchesQuery(KeycodeEntryDto entry, string query, bool useMac)
    {
        string display = entry.GetDisplayLabel(useMac);
        return entry.QmkId.Contains(query, StringComparison.OrdinalIgnoreCase)
            || display.Contains(query, StringComparison.OrdinalIgnoreCase)
            || entry.Label.Contains(query, StringComparison.OrdinalIgnoreCase)
            || entry.Aliases.Any(a => a.Contains(query, StringComparison.OrdinalIgnoreCase));
    }

    private void OsLabelsToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }
        KeyboardCanvas.UseMacLabels = OsLabelsToggle.IsOn;
        MacroEditor.SetUseMacLabels(OsLabelsToggle.IsOn);
        DynamicEntriesView.SetUseMacLabels(OsLabelsToggle.IsOn);
        RefreshPaletteItems();
        PersistCurrentSettings();
    }

    private void PaletteSearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }
        RefreshPaletteItems();
    }

    private async void PaletteKeyButton_Click(object sender, RoutedEventArgs e)
    {
        if ((sender as Button)?.Tag is not PaletteKeyItem item)
        {
            return;
        }
        await ApplyKeycodeToSelectedSlotAsync(item.Code, item.QmkId);
    }

    private async Task ApplyKeycodeToSelectedSlotAsync(ushort keycode, string displayHint)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            StatusText.Text = "No keyboard session is open.";
            return;
        }
        if (_selectedKeyInfo is null)
        {
            StatusText.Text = "Select a key or rotary encoder on the keyboard first.";
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Read-Only Safety is ON — turn it off in the toolbar to edit.";
            return;
        }

        ulong sid = _sessionId.Value;
        KeyGeometryDto geom = _selectedKeyInfo.Geometry;
        byte layer = (byte)_activeLayer;

        try
        {
            KeycodeLabelDto updatedLabel;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                if (geom.EncoderIndex.HasValue && geom.EncoderDir.HasValue)
                {
                    byte encIdx = geom.EncoderIndex.Value;
                    byte encDir = geom.EncoderDir.Value;
                    EncoderBindingDto enc = await Task.Run(() =>
                        VialCoreClient.SetEncoder(sid, layer, encIdx, encDir, keycode));
                    updatedLabel = encDir == 0 ? enc.CounterClockwise : enc.Clockwise;
                    if (_sessionId == sid && _currentSnapshot is not null && layer < _currentSnapshot.Encoders.Count)
                    {
                        int pos = _currentSnapshot.Encoders[layer].FindIndex(x => x.EncoderIndex == encIdx);
                        if (pos >= 0)
                        {
                            _currentSnapshot.Encoders[layer][pos] = enc;
                        }
                    }
                }
                else if (geom.Row.HasValue && geom.Col.HasValue)
                {
                    byte row = geom.Row.Value;
                    byte col = geom.Col.Value;
                    updatedLabel = await Task.Run(() =>
                        VialCoreClient.SetKeycode(sid, layer, row, col, keycode));
                    if (_sessionId == sid && _currentSnapshot is not null)
                    {
                        _currentSnapshot.Keymap[layer][row][col] = updatedLabel;
                    }
                }
                else
                {
                    StatusText.Text = "Selected slot cannot be edited.";
                    return;
                }
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_sessionId != sid || _currentSnapshot is null)
            {
                return;
            }

            _selectedKeyInfo = new SelectedKeyInfo
            {
                Geometry = geom,
                Kind = _selectedKeyInfo.Kind,
                SlotLabel = _selectedKeyInfo.SlotLabel,
                Keycode = updatedLabel
            };
            UpdateSelectedKeyBanner(_selectedKeyInfo);
            KeyboardCanvas.UpdateSnapshot(_currentSnapshot, preserveSelection: true);
            StatusText.Text = $"Set {_selectedKeyInfo.SlotLabel} (Layer {layer}) to {updatedLabel.QmkId}.";
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not assign {displayHint}: {ex.Message}";
        }
    }

    private async void AnyKeyButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            if (!_sessionId.HasValue || _currentSnapshot is null)
            {
                return;
            }
            if (_selectedKeyInfo is null)
            {
                StatusText.Text = "Select a key or rotary encoder on the keyboard first.";
                return;
            }
            if (IsReadOnlyActive)
            {
                StatusText.Text = "Read-Only Safety is ON — turn it off in the toolbar to edit.";
                return;
            }

            ulong expectedSid = _sessionId.Value;
            KeycodeLabelDto? parsedResult = _selectedKeyInfo.Keycode;
            uint activeProtocol = _currentSnapshot.EffectiveKeycodeProtocol;
            ContentDialogResult result;

            using (IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog())
            {
                if (dialogScope is null)
                {
                    return;
                }

                var input = new TextBox
                {
                    PlaceholderText = "Examples: KC_A, LCTL(KC_C), LT(1, KC_SPC), 0x0004",
                    Text = _selectedKeyInfo.Keycode.QmkId
                };
                var preview = new TextBlock
                {
                    Text = $"Preview: {_selectedKeyInfo.Keycode.QmkId} (0x{_selectedKeyInfo.Keycode.Code:X4})",
                    FontSize = 12,
                    Style = ThemeStyles.Get("SecondaryTextStyle")
                };

                var panel = new StackPanel { Spacing = 8 };
                panel.Children.Add(new TextBlock
                {
                    Text = $"Enter any QMK/Vial keycode for {_selectedKeyInfo.SlotLabel} (Layer {_activeLayer}):",
                    FontSize = 12,
                    TextWrapping = TextWrapping.Wrap
                });
                panel.Children.Add(input);
                panel.Children.Add(preview);

                var dialog = new ContentDialog
                {
                    Title = "Assign Raw QMK Keycode",
                    Content = panel,
                    PrimaryButtonText = "Apply",
                    CloseButtonText = "Cancel",
                    DefaultButton = ContentDialogButton.Primary,
                    IsPrimaryButtonEnabled = parsedResult is not null,
                    RequestedTheme = RootGrid.ActualTheme,
                    XamlRoot = RootGrid.XamlRoot
                };

                input.TextChanged += (_, _) =>
                {
                    try
                    {
                        parsedResult = VialCoreClient.ParseKeycodeForProtocol(input.Text, activeProtocol);
                        preview.Text = $"Preview: {parsedResult.QmkId} (0x{parsedResult.Code:X4})";
                    }
                    catch (Exception ex)
                    {
                        parsedResult = null;
                        preview.Text = ex.Message;
                    }
                    dialog.IsPrimaryButtonEnabled = parsedResult is not null;
                };

                result = await dialog.ShowAsync();
            }

            if (result == ContentDialogResult.Primary && parsedResult is not null && _sessionId == expectedSid && !IsReadOnlyActive)
            {
                await ApplyKeycodeToSelectedSlotAsync(parsedResult.Code, parsedResult.QmkId);
            }
        }
        catch (Exception ex)
        {
            AppLog.LogError("AnyKeyDialog", ex);
            StatusText.Text = $"Could not open keycode dialog: {ex.Message}";
        }
    }

    private void KeyboardCanvas_KeySelected(object? sender, SelectedKeyInfo e)
    {
        _selectedKeyInfo = e;
        UpdateSelectedKeyBanner(e);
        UpdatePerfHud();
    }

    private void UpdateSelectedKeyBanner(SelectedKeyInfo e)
    {
        string display = string.IsNullOrEmpty(e.Keycode.DisplayText)
            ? e.Keycode.QmkId
            : e.Keycode.DisplayText;
        SelectedKeyTitle.Text = $"{e.Kind}: {display}";
        SelectedKeySubtitle.Text = $"{e.Keycode.QmkId} (0x{e.Keycode.Code:X4}) · {e.SlotLabel} · Layer {_activeLayer}";
    }

    private async void LockActionButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null || _isLockBusy || _isUnlocking)
        {
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Turn off Read-Only Safety to unlock or lock this keyboard.";
            return;
        }

        ulong sid = _sessionId.Value;

        if (_currentSnapshot.IsSideloaded)
        {
            LockActionButton.Content = "VIA · Unlocked";
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(true);
            return;
        }

        _isLockBusy = true;
        UpdateSafetyUi();

        if (_currentSnapshot.Unlocked)
        {
            StopUnlockPolling(clearHighlights: true);
            StopMatrixPolling();
            try
            {
                await _sessionLock.WaitAsync();
                try
                {
                    if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                    {
                        return;
                    }
                    await Task.Run(() => VialCoreClient.Lock(sid));
                }
                finally
                {
                    _sessionLock.Release();
                }

                if (_sessionId == sid && _currentSnapshot is not null)
                {
                    _currentSnapshot.Unlocked = false;
                    _currentSnapshot.UnlockInProgress = false;
                    StatusText.Text = "Keyboard locked.";
                }
            }
            catch (Exception ex)
            {
                StatusText.Text = $"Could not lock keyboard: {ex.Message}";
            }
            finally
            {
                _isLockBusy = false;
                UpdateSafetyUi();
                QueueFocusMatrixSinkIfActive();
            }
            return;
        }

        // Start unlock sequence and highlight unlock_keys directly on both canvases.
        try
        {
            UnlockPollResultDto poll;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                poll = await Task.Run(() => VialCoreClient.UnlockStart(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null || IsReadOnlyActive)
            {
                return;
            }

            if (poll.Unlocked)
            {
                _currentSnapshot.Unlocked = true;
                _currentSnapshot.UnlockInProgress = false;
                SyncMatrixPollingState();
                StatusText.Text = "Keyboard unlocked.";
                return;
            }

            _isUnlocking = true;
            _unlockMaxCounter = Math.Max((byte)1, poll.Counter);
            _currentSnapshot.UnlockInProgress = true;
            ShowUnlockHighlights();
            UnlockBanner.Visibility = Visibility.Visible;
            UnlockBannerTitle.Text = _isMockSession
                ? "Unlocking virtual keyboard..."
                : BuildUnlockPromptTitle(_currentSnapshot);
            UnlockBannerSubtitle.Text = _isMockSession
                ? "Virtual unlock finishes automatically in about 2 seconds."
                : "Hold those keys together until the bar fills. Release early to reset.";
            UnlockProgressBar.Value = 0;
            UnlockCountdownText.Text = $"{poll.Counter} left";
            _unlockPollTimer.Start();
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not start unlock: {ex.Message}";
        }
        finally
        {
            _isLockBusy = false;
            UpdateSafetyUi();
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void ShowUnlockHighlights()
    {
        if (_currentSnapshot is null)
        {
            return;
        }
        List<(byte Row, byte Col)> coords = _currentSnapshot.UnlockKeys
            .Where(pair => pair.Count >= 2)
            .Select(pair => (pair[0], pair[1]))
            .ToList();
        KeyboardCanvas.SetHighlightedKeys(coords);
        MatrixCanvas.SetHighlightedKeys(coords);
    }

    private static string BuildUnlockPromptTitle(KeyboardSnapshotDto snapshot)
    {
        List<string> labels = [];
        if (snapshot.Keymap.Count > 0)
        {
            foreach (List<byte> pair in snapshot.UnlockKeys)
            {
                if (pair.Count < 2)
                {
                    continue;
                }
                int r = pair[0];
                int c = pair[1];
                if (r < snapshot.Keymap[0].Count && c < snapshot.Keymap[0][r].Count)
                {
                    KeycodeLabelDto kc = snapshot.Keymap[0][r][c];
                    string text = string.IsNullOrEmpty(kc.Label) ? kc.QmkId : kc.Label;
                    labels.Add(text);
                }
            }
        }
        return labels.Count > 0
            ? $"Hold {string.Join(" + ", labels)} on your keyboard..."
            : "Hold the highlighted unlock keys on your keyboard...";
    }

    private void MacroEditor_UnlockRequested(object? sender, EventArgs e)
    {
        LockActionButton_Click(this, new RoutedEventArgs());
    }

    private void MacroEditor_MacrosSaved(object? sender, MacroSaveResultDto result)
    {
        if (_currentSnapshot is null)
        {
            return;
        }
        _currentSnapshot.Macros = result.Macros;
        _currentSnapshot.MacroUsedBytes = result.UsedBytes;
        _currentSnapshot.MacroMemory = (ushort)Math.Clamp(result.TotalBytes, 0, ushort.MaxValue);
    }

    private void MacroEditor_StatusMessage(object? sender, string message)
    {
        StatusText.Text = message;
    }

    private void CancelUnlockButton_Click(object sender, RoutedEventArgs e)
    {
        StopUnlockPolling(clearHighlights: true);
        UpdateSafetyUi();
        StatusText.Text = "Stopped waiting for unlock.";
        QueueFocusMatrixSinkIfActive();
    }

    private void StopUnlockPolling(bool clearHighlights)
    {
        _unlockPollTimer.Stop();
        _isUnlocking = false;
        UnlockBanner.Visibility = Visibility.Collapsed;
        if (_currentSnapshot is not null && !_currentSnapshot.Unlocked)
        {
            _currentSnapshot.UnlockInProgress = false;
        }
        if (clearHighlights)
        {
            KeyboardCanvas.SetHighlightedKeys(null);
            MatrixCanvas.SetHighlightedKeys(null);
        }
    }

    private async void UnlockPollTimer_Tick(object? sender, object e)
    {
        if (_isClosing || !_isUnlocking || _isUnlockPollTick || !_sessionId.HasValue || IsReadOnlyActive)
        {
            if (IsReadOnlyActive && _isUnlocking)
            {
                StopUnlockPolling(clearHighlights: true);
                UpdateSafetyUi();
            }
            return;
        }

        _isUnlockPollTick = true;
        ulong sid = _sessionId.Value;

        try
        {
            UnlockPollResultDto poll;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                poll = await Task.Run(() => VialCoreClient.UnlockPoll(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null || !_isUnlocking || IsReadOnlyActive)
            {
                return;
            }

            if (poll.Counter > _unlockMaxCounter)
            {
                _unlockMaxCounter = poll.Counter;
            }

            double pct = Math.Clamp(
                (_unlockMaxCounter - poll.Counter) * 100.0 / Math.Max(1, (int)_unlockMaxCounter),
                0.0,
                100.0);
            UnlockProgressBar.Value = poll.Unlocked ? 100.0 : pct;
            UnlockCountdownText.Text = poll.Unlocked ? "Done" : $"{poll.Counter} left";

            if (poll.Unlocked)
            {
                _currentSnapshot.Unlocked = true;
                _currentSnapshot.UnlockInProgress = false;
                StopUnlockPolling(clearHighlights: true);
                UpdateSafetyUi();
                SyncMatrixPollingState();
                StatusText.Text = "Keyboard unlocked.";
            }
        }
        catch (Exception ex)
        {
            if (_isClosing)
            {
                return;
            }
            StopUnlockPolling(clearHighlights: true);
            UpdateSafetyUi();
            StatusText.Text = $"Unlock polling failed: {ex.Message}";
        }
        finally
        {
            _isUnlockPollTick = false;
        }
    }

    private void SyncMatrixPollingState()
    {
        bool shouldPoll = MainTabs.SelectedItem == TabMatrixTester
            && _sessionId.HasValue
            && _currentSnapshot?.Unlocked == true;

        if (shouldPoll)
        {
            if (!_matrixPollTimer.IsEnabled)
            {
                _matrixPollTimer.Start();
            }
        }
        else
        {
            StopMatrixPolling();
        }
    }

    private void StopMatrixPolling()
    {
        _matrixPollTimer.Stop();
    }

    private async void MatrixPollTimer_Tick(object? sender, object e)
    {
        if (_isClosing || _isMatrixPolling || !_sessionId.HasValue || _currentSnapshot?.Unlocked != true)
        {
            return;
        }
        if (MainTabs.SelectedItem != TabMatrixTester)
        {
            StopMatrixPolling();
            return;
        }

        _isMatrixPolling = true;
        ulong sid = _sessionId.Value;

        try
        {
            bool[][] matrix;
            await _sessionLock.WaitAsync();
            try
            {
                matrix = await Task.Run(() => VialCoreClient.PollMatrix(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null)
            {
                return;
            }

            HashSet<(byte Row, byte Col)> currentPressed = [];
            for (int r = 0; r < matrix.Length; r++)
            {
                for (int c = 0; c < matrix[r].Length; c++)
                {
                    if (matrix[r][c])
                    {
                        var coord = ((byte)r, (byte)c);
                        currentPressed.Add(coord);
                        _testedMatrixKeys.Add(coord);
                    }
                }
            }

            // Skip expensive UI restyling when neither active presses nor tested keys changed.
            if (!currentPressed.SetEquals(_lastMatrixPressed) || _testedMatrixKeys.Count != _lastMatrixTestedCount)
            {
                _lastMatrixPressed = currentPressed;
                MatrixCanvas.UpdateMatrixState(matrix, _testedMatrixKeys);
                UpdateMatrixTestedCounter();
            }
        }
        catch (Exception ex)
        {
            if (_isClosing)
            {
                return;
            }
            StopMatrixPolling();
            StatusText.Text = $"Matrix tester stopped: {ex.Message}";
        }
        finally
        {
            _isMatrixPolling = false;
        }
    }

    private async void MatrixCanvas_MatrixKeyClicked(object? sender, (byte Row, byte Col) coord)
    {
        if (!_isMockSession || !_sessionId.HasValue || _currentSnapshot?.Unlocked != true)
        {
            return;
        }

        ulong sid = _sessionId.Value;
        bool nextPressed = !_mockPressedKeys.Contains(coord);

        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                await Task.Run(() => VialCoreClient.MockSetMatrixKey(sid, coord.Row, coord.Col, nextPressed));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (nextPressed)
            {
                _mockPressedKeys.Add(coord);
                _testedMatrixKeys.Add(coord);
            }
            else
            {
                _mockPressedKeys.Remove(coord);
            }
            StatusText.Text = $"Virtual key ({coord.Row}, {coord.Col}) {(nextPressed ? "pressed" : "released")}.";
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not simulate key press: {ex.Message}";
        }
    }

    private async void MatrixResetButton_Click(object sender, RoutedEventArgs e)
    {
        _testedMatrixKeys.Clear();
        _mockPressedKeys.Clear();
        _lastMatrixPressed.Clear();
        _lastMatrixTestedCount = -1;

        if (_isMockSession && _sessionId.HasValue && _currentSnapshot?.Unlocked == true)
        {
            ulong sid = _sessionId.Value;
            byte rows = _currentSnapshot.Rows;
            byte cols = _currentSnapshot.Cols;
            try
            {
                await _sessionLock.WaitAsync();
                try
                {
                    await Task.Run(() =>
                    {
                        for (byte r = 0; r < rows; r++)
                        {
                            for (byte c = 0; c < cols; c++)
                            {
                                VialCoreClient.MockSetMatrixKey(sid, r, c, false);
                            }
                        }
                    });
                }
                finally
                {
                    _sessionLock.Release();
                }
            }
            catch
            {
                // Ignore mock reset errors.
            }
        }
        MatrixCanvas.UpdateMatrixState(null, _testedMatrixKeys);
        UpdateMatrixTestedCounter();
        QueueFocusMatrixSinkIfActive();
    }

    private void UpdateMatrixTestedCounter()
    {
        if (_lastMatrixTestedCount == _testedMatrixKeys.Count)
        {
            return;
        }
        _lastMatrixTestedCount = _testedMatrixKeys.Count;
        MatrixTestedCounterText.Text = $"Tested: {_testedMatrixKeys.Count} / {_totalPhysicalMatrixKeys} keys";
    }

    private async void SaveVilButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            return;
        }

        ulong expectedSid = _sessionId.Value;
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileSavePicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                    SuggestedFileName = $"{SanitizeFileName(_currentSnapshot.Name)}.vil"
                };
                picker.FileTypeChoices.Add("Vial Backup", [".vil"]);
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSaveFileAsync();
            }

            if (file is null || _isClosing || _sessionId != expectedSid)
            {
                return;
            }

            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != expectedSid)
                {
                    return;
                }
                await Task.Run(() => VialCoreClient.SaveVil(expectedSid, file.Path));
            }
            finally
            {
                _sessionLock.Release();
            }
            StatusText.Text = $"Saved backup to {file.Name}.";
        }
        catch (Exception ex)
        {
            AppLog.LogError("SaveVil", ex);
            ShowError($"Could not save .vil backup: {ex.Message}");
            StatusText.Text = "Failed to save .vil backup.";
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private async void LoadVilButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Read-Only Safety is ON — turn it off to restore a .vil backup.";
            QueueFocusMatrixSinkIfActive();
            return;
        }

        ulong expectedSid = _sessionId.Value;
        string expectedName = _currentSnapshot.Name;
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileOpenPicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary
                };
                picker.FileTypeFilter.Add(".vil");
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSingleFileAsync();
            }

            if (file is null || _isClosing || _sessionId != expectedSid || IsReadOnlyActive)
            {
                return;
            }

            if (!_isMockSession)
            {
                ContentDialogResult confirmResult;
                using (IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog())
                {
                    if (dialogScope is null)
                    {
                        return;
                    }
                    var confirm = new ContentDialog
                    {
                        Title = "Restore .vil Backup?",
                        Content = $"This will write any changed keys, encoders, and layout options from '{file.Name}' directly to {expectedName}.",
                        PrimaryButtonText = "Restore",
                        CloseButtonText = "Cancel",
                        DefaultButton = ContentDialogButton.Close,
                        RequestedTheme = RootGrid.ActualTheme,
                        XamlRoot = RootGrid.XamlRoot
                    };
                    confirmResult = await confirm.ShowAsync();
                }

                if (confirmResult != ContentDialogResult.Primary || _isClosing || _sessionId != expectedSid || IsReadOnlyActive)
                {
                    return;
                }
            }

            LoadVilResultDto? result = null;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != expectedSid || IsReadOnlyActive)
                {
                    return;
                }
                result = await Task.Run(() => VialCoreClient.LoadVil(expectedSid, file.Path, ignoreUid: false));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (result is null || _isClosing || _sessionId != expectedSid)
            {
                return;
            }

            _currentSnapshot = result.Snapshot;
            _selectedKeyInfo = null;
            SelectedKeyTitle.Text = "Click any key or rotary encoder above to select it.";
            SelectedKeySubtitle.Text = string.Empty;
            InitLayoutOptionValues(result.Snapshot);
            BuildLayoutOptionsUi(result.Snapshot);
            KeyboardCanvas.SetKeyboard(result.Snapshot, _activeLayer, _selectedLayoutOptions);
            MatrixCanvas.SetKeyboard(result.Snapshot, 0, _selectedLayoutOptions);
            MacroEditor.UpdateFromSnapshot(result.Snapshot);
            DynamicEntriesView.UpdateFromSnapshot(result.Snapshot);
            QmkSettingsView.UpdateFromSnapshot(result.Snapshot);

            RestoreSummaryDto s = result.Summary;
            List<string> parts =
            [
                $"{s.KeysUpdated} keys",
                $"{s.EncodersUpdated} encoders"
            ];
            if (s.LayoutOptionsUpdated)
            {
                parts.Add("layout options");
            }
            if (s.MacrosUpdated > 0)
            {
                parts.Add($"{s.MacrosUpdated} macros");
            }
            if (s.TapDancesUpdated > 0)
            {
                parts.Add($"{s.TapDancesUpdated} tap dances");
            }
            if (s.CombosUpdated > 0)
            {
                parts.Add($"{s.CombosUpdated} combos");
            }
            if (s.KeyOverridesUpdated > 0)
            {
                parts.Add($"{s.KeyOverridesUpdated} overrides");
            }
            if (s.AltRepeatKeysUpdated > 0)
            {
                parts.Add($"{s.AltRepeatKeysUpdated} alt repeats");
            }
            if (s.SettingsUpdated > 0)
            {
                parts.Add($"{s.SettingsUpdated} settings");
            }
            string tail = s.MacrosSkippedLocked
                ? " (unlock keyboard to restore macros)."
                : (s.SkippedOutOfBounds > 0 ? $" ({s.SkippedOutOfBounds} out-of-bounds skipped)." : ".");
            StatusText.Text = $"Restored {string.Join(", ", parts)}{tail}";
        }
        catch (Exception ex)
        {
            AppLog.LogError("LoadVil", ex);
            ShowError($"Could not load .vil backup: {ex.Message}");
            StatusText.Text = "Failed to restore .vil backup.";
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private static string SanitizeFileName(string name)
    {
        char[] invalid = Path.GetInvalidFileNameChars();
        string cleaned = new string(name.Select(ch => invalid.Contains(ch) ? '_' : ch).ToArray()).Trim();
        return string.IsNullOrEmpty(cleaned) ? "keyboard" : cleaned;
    }

    private async void SideloadJsonButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileOpenPicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary
                };
                picker.FileTypeFilter.Add(".json");
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSingleFileAsync();
            }

            if (file is null || _isClosing)
            {
                return;
            }

            await LoadSelectedDeviceAsync(sideloadJsonPath: file.Path);
        }
        catch (Exception ex)
        {
            AppLog.LogError("SideloadJson", ex);
            ShowError($"Could not sideload VIA JSON: {ex.Message}");
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void ThemeComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }

        string themeKey = ThemeComboBox.SelectedIndex switch
        {
            1 => "light",
            2 => "dark",
            _ => "system"
        };
        ApplyTheme(themeKey, persist: true);
    }

    private void ApplyTheme(string themeKey, bool persist)
    {
        _settings.Theme = themeKey;
        RootGrid.RequestedTheme = themeKey switch
        {
            "light" => ElementTheme.Light,
            "dark" => ElementTheme.Dark,
            _ => ElementTheme.Default
        };
        SyncNativeWindowTheme();
        if (persist)
        {
            PersistCurrentSettings();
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

    private void BackdropComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }

        string backdropKey = BackdropComboBox.SelectedIndex switch
        {
            1 => "mica_alt",
            2 => "acrylic",
            3 => "solid",
            _ => "mica"
        };
        ApplyBackdrop(backdropKey, persist: true);
        UpdatePerfHud();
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

    private static int ThemeKeyToIndex(string key) => key switch
    {
        "light" => 1,
        "dark" => 2,
        _ => 0
    };

    private static int BackdropKeyToIndex(string key) => key switch
    {
        "mica_alt" => 1,
        "acrylic" => 2,
        "solid" => 3,
        _ => 0
    };

    private void PersistCurrentSettings(bool immediate = false)
    {
        _settings.UseMacLabels = OsLabelsToggle.IsOn;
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
            MainTabs.SelectedItem = TabMatrixTester;
            await Task.Delay(150);
            if (!IsMatrixInputSuppressed || AccessKeyManager.AreKeyTipsEnabled)
            {
                throw new InvalidOperationException("Matrix Tester keyboard isolation did not activate.");
            }

            MainTabs.SelectedItem = TabKeymap;
            await Task.Delay(100);
            if (IsMatrixInputSuppressed || !AccessKeyManager.AreKeyTipsEnabled)
            {
                throw new InvalidOperationException("Matrix Tester keyboard isolation did not deactivate.");
            }

            UpdatePerfHud();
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

    private void MainTabs_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (!_initialized || sender.SelectedItem is null)
        {
            return;
        }

        bool isKeymap = sender.SelectedItem == TabKeymap;
        bool isMacros = sender.SelectedItem == TabMacros;
        bool isLighting = sender.SelectedItem == TabLighting;
        bool isDynamic = sender.SelectedItem == TabTapDance
            || sender.SelectedItem == TabCombos
            || sender.SelectedItem == TabKeyOverrides
            || sender.SelectedItem == TabAltRepeatKey;
        bool isQmkSettings = sender.SelectedItem == TabQmkSettings;
        bool isMatrix = sender.SelectedItem == TabMatrixTester;

        if (!isMacros)
        {
            MacroEditor.StopRecordingIfActive();
        }

        if (isDynamic)
        {
            DynamicEntriesView.SwitchKind(CurrentDynamicKind());
        }

        KeymapView.Visibility = isKeymap ? Visibility.Visible : Visibility.Collapsed;
        MacroEditor.Visibility = isMacros ? Visibility.Visible : Visibility.Collapsed;
        LightingEditor.Visibility = isLighting ? Visibility.Visible : Visibility.Collapsed;
        DynamicEntriesView.Visibility = isDynamic ? Visibility.Visible : Visibility.Collapsed;
        QmkSettingsView.Visibility = isQmkSettings ? Visibility.Visible : Visibility.Collapsed;
        MatrixTesterView.Visibility = isMatrix ? Visibility.Visible : Visibility.Collapsed;

        UpdateMatrixInputIsolation(isMatrix);
        SyncMatrixPollingState();
    }

    private void ToolbarComboBox_DropDownClosed(object? sender, object e)
    {
        QueueFocusMatrixSinkIfActive();
    }

    private void MainWindow_Activated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated)
        {
            // Avoid dangling held keys if the user Alt-Tabs away while recording a macro.
            MacroEditor.StopRecordingIfActive();
        }
        else
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void RootGrid_SuppressMatrixKey(object sender, KeyRoutedEventArgs e)
    {
        if (IsMatrixInputSuppressed)
        {
            e.Handled = true;
        }
    }

    private void RootGrid_CharacterReceived(UIElement sender, CharacterReceivedRoutedEventArgs args)
    {
        if (IsMatrixInputSuppressed)
        {
            args.Handled = true;
        }
    }

    private void RootGrid_ProcessKeyboardAccelerators(UIElement sender, ProcessKeyboardAcceleratorEventArgs args)
    {
        if (IsMatrixInputSuppressed)
        {
            args.Handled = true;
        }
    }

    private void RootGrid_ContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        // Block keyboard-triggered context menus (Menu/Apps key, Shift+F10) without blocking mouse right-clicks.
        if (IsMatrixInputSuppressed && !args.TryGetPosition(RootGrid, out _))
        {
            args.Handled = true;
        }
    }

    private void FocusManager_GettingFocus(object? sender, GettingFocusEventArgs args)
    {
        // Cancel keyboard-driven focus changes (Tab, Shift+Tab, arrow keys) while Matrix Tester is open.
        if (IsMatrixInputSuppressed && args.InputDevice == FocusInputDeviceKind.Keyboard)
        {
            args.TryCancel();
        }
    }

    private void UpdateMatrixInputIsolation(bool active)
    {
        RefreshMatrixInputSuppressedCache();
        AccessKeyManager.AreKeyTipsEnabled = !active;
        if (active)
        {
            AccessKeyManager.ExitDisplayMode();
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void ParkFocusOnMatrixSinkIfActive()
    {
        if (IsMatrixInputSuppressed && MatrixTesterView.Visibility == Visibility.Visible)
        {
            MatrixCanvas.Focus(FocusState.Programmatic);
        }
    }

    private void QueueFocusMatrixSinkIfActive()
    {
        if (!IsMatrixInputSuppressed)
        {
            return;
        }

        ParkFocusOnMatrixSinkIfActive();
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, ParkFocusOnMatrixSinkIfActive);
    }

    private void InstallWindowSubclass()
    {
        nint hwnd = WindowNative.GetWindowHandle(this);
        if (hwnd == 0 || _subclassInstalled)
        {
            return;
        }

        // Keep the delegate alive in a field so the GC never collects it while installed.
        _windowSubclassProc = MainWindowSubclassProc;
        if (SetWindowSubclass(hwnd, _windowSubclassProc, MatrixInputSubclassId, 0))
        {
            _subclassHwnd = hwnd;
            _subclassInstalled = true;
        }
    }

    private void UninstallWindowSubclass()
    {
        if (!_subclassInstalled || _subclassHwnd == 0 || _windowSubclassProc is null)
        {
            return;
        }

        RemoveWindowSubclass(_subclassHwnd, _windowSubclassProc, MatrixInputSubclassId);
        _subclassInstalled = false;
        _subclassHwnd = 0;
        _windowSubclassProc = null;
    }

    private nint MainWindowSubclassProc(
        nint hWnd,
        uint uMsg,
        nuint wParam,
        nint lParam,
        nuint uIdSubclass,
        nuint dwRefData)
    {
        if (uMsg == WmNcDestroy)
        {
            UninstallWindowSubclass();
            return DefSubclassProc(hWnd, uMsg, wParam, lParam);
        }

        // Fast USB plug/unplug detection (catches quick replugs within the 2.5s timer window).
        if (uMsg == WmDeviceChange && wParam == DbtDevnodesChanged && _initialized && !_isClosing)
        {
            DispatcherQueue.TryEnqueue(() =>
            {
                if (!_isClosing)
                {
                    _usbDebounceTimer.Stop();
                    _usbDebounceTimer.Start();
                }
            });
        }

        if (_isMatrixInputSuppressed)
        {
            if (uMsg == WmSysCommand)
            {
                nuint cmd = wParam & 0xFFF0;
                if (cmd == ScKeyMenu)
                {
                    return 0;
                }

                // Block keyboard Alt+F4 while still letting the window close button and Close() work.
                if (cmd == ScClose
                    && lParam == 0
                    && (GetKeyState(VkMenu) & 0x8000) != 0
                    && (GetKeyState(VkF4) & 0x8000) != 0)
                {
                    return 0;
                }
            }
            else if (uMsg == WmMenuChar)
            {
                return MncCloseResult;
            }
            else if (uMsg is WmKeyDown or WmKeyUp or WmChar or WmSysKeyDown or WmSysKeyUp or WmSysChar)
            {
                return 0;
            }
        }

        return DefSubclassProc(hWnd, uMsg, wParam, lParam);
    }

    private DynamicEntryKind CurrentDynamicKind() => MainTabs.SelectedItem switch
    {
        var item when item == TabCombos => DynamicEntryKind.Combo,
        var item when item == TabKeyOverrides => DynamicEntryKind.KeyOverride,
        var item when item == TabAltRepeatKey => DynamicEntryKind.AltRepeatKey,
        _ => DynamicEntryKind.TapDance
    };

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

    private void UpdatePerfHud()
    {
        double ramMb;
        using (Process proc = Process.GetCurrentProcess())
        {
            ramMb = proc.WorkingSet64 / (1024.0 * 1024.0);
        }
        double scalePercent = (_subscribedXamlRoot?.RasterizationScale ?? 1.0) * 100.0;
        PerfHudText.Text = $"Startup: {_startupMs:F0} ms | RAM: {ramMb:F0} MB | Scale: {scalePercent:F0}%";
    }

    private void SetLoading(bool isLoading, string message)
    {
        _isLoading = isLoading;
        LoadingOverlay.Visibility = isLoading ? Visibility.Visible : Visibility.Collapsed;
        LoadingText.Text = message;
        RefreshButton.IsEnabled = !isLoading;
        DeviceComboBox.IsEnabled = !isLoading;
        SideloadJsonButton.IsEnabled = !isLoading;
    }

    private void ShowError(string message)
    {
        ErrorBanner.Visibility = Visibility.Visible;
        ErrorBannerText.Text = message;
    }

    private void HideError()
    {
        ErrorBanner.Visibility = Visibility.Collapsed;
        ErrorBannerText.Text = string.Empty;
    }

    private sealed record DeviceEntry(string Label, string Path);
    public sealed record PaletteKeyItem(string DisplayLabel, string QmkId, string Tooltip, ushort Code);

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

    private delegate nint SubclassProc(
        nint hWnd,
        uint uMsg,
        nuint wParam,
        nint lParam,
        nuint uIdSubclass,
        nuint dwRefData);

    [DllImport("comctl32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetWindowSubclass(
        nint hWnd,
        SubclassProc pfnSubclass,
        nuint uIdSubclass,
        nuint dwRefData);

    [DllImport("comctl32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RemoveWindowSubclass(
        nint hWnd,
        SubclassProc pfnSubclass,
        nuint uIdSubclass);

    [DllImport("comctl32.dll")]
    private static extern nint DefSubclassProc(nint hWnd, uint uMsg, nuint wParam, nint lParam);

    [DllImport("user32.dll")]
    private static extern short GetKeyState(int nVirtKey);
}
