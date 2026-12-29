using System.Diagnostics;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Vessil.WinUi.Controls;
using Vessil.WinUi.Native;

namespace Vessil.WinUi;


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
    private const int MinWidthDip = 1140;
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
    private DeviceInfoDto? _activeDeviceInfo;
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
    private bool _suppressOsLabelsChange;
    private bool _suppressLockChange;
    private bool _suppressThemeChange;
    private bool _suppressBackdropChange;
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
            && TabMatrixTester.IsChecked == true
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
        SetThemeUiState(_settings.Theme);
        ApplyTheme(_settings.Theme, persist: false);
        SetBackdropUiState(_settings.Backdrop);
        ApplyBackdrop(_settings.Backdrop, persist: false);
        SetOsLabelsUiState(_settings.UseMacLabels);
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
    }

    private bool IsReadOnlyActive => ReadOnlySegment.IsChecked == true;
    private bool IsMacLabelsActive => MacLabelsSegment.IsChecked == true;

    private void SetReadOnlyUiState(bool readOnly)
    {
        _suppressReadOnlyChange = true;
        ReadOnlySegment.IsChecked = readOnly;
        EditingSegment.IsChecked = !readOnly;
        _suppressReadOnlyChange = false;
    }

    private void SetOsLabelsUiState(bool useMac)
    {
        _suppressOsLabelsChange = true;
        MacLabelsSegment.IsChecked = useMac;
        WinLabelsSegment.IsChecked = !useMac;
        _suppressOsLabelsChange = false;
    }

    private void SetLockUiState(bool unlocked)
    {
        _suppressLockChange = true;
        UnlockedSegment.IsChecked = unlocked;
        LockedSegment.IsChecked = !unlocked;
        _suppressLockChange = false;
    }

    private void UpdateSafetyUi()
    {
        bool readOnly = IsReadOnlyActive;
        bool hasSession = _sessionId.HasValue && _currentSnapshot is not null;

        bool isSideloaded = _currentSnapshot?.IsSideloaded == true;
        bool canLockOrUnlock = hasSession && !readOnly && !isSideloaded && !_isUnlocking && !_isLockBusy;
        LockedSegment.IsEnabled = canLockOrUnlock;
        UnlockedSegment.IsEnabled = canLockOrUnlock;
        MatrixUnlockButton.IsEnabled = canLockOrUnlock;
        MacroEditor.SetUnlockBusy(_isUnlocking || _isLockBusy);

        string lockTip = !hasSession
            ? "Connect or select a keyboard first."
            : (isSideloaded
                ? "VIA sideloaded keyboards do not have a Vial security lock."
                : (readOnly
                    ? "Turn off Read-Only Safety to unlock or lock this keyboard."
                    : (_isUnlocking
                        ? "Unlock in progress. Hold the highlighted keys or click Stop on the banner."
                        : (_currentSnapshot!.Unlocked
                            ? "Keyboard is unlocked. Click Locked to re-lock."
                            : "Keyboard is locked. Click Unlocked to start the Vial unlock sequence."))));
        ToolTipService.SetToolTip(LockActionTooltipWrapper, lockTip);
        ToolTipService.SetToolTip(MatrixUnlockTooltipWrapper, lockTip);

        AboutKeyboardButton.IsEnabled = hasSession && !_isLoading;
        ToolTipService.SetToolTip(
            AboutKeyboardTooltipWrapper,
            hasSession ? $"About {_currentSnapshot!.Name}..." : "Connect or select a keyboard first.");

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
            UnlockedSegment.Content = "Unlocked";
            SetLockUiState(false);
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(false);
            return;
        }

        if (_currentSnapshot.IsSideloaded)
        {
            UnlockedSegment.Content = "Unlocked";
            SetLockUiState(true);
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(true);
        }
        else if (_currentSnapshot.Unlocked)
        {
            UnlockedSegment.Content = "Unlocked";
            SetLockUiState(true);
            MatrixLockedBanner.Visibility = Visibility.Collapsed;
            MacroEditor.SetUnlocked(true);
        }
        else if (_isUnlocking || _currentSnapshot.UnlockInProgress)
        {
            UnlockedSegment.Content = "Unlocking…";
            SetLockUiState(true);
            MatrixLockedBanner.Visibility = Visibility.Visible;
            MacroEditor.SetUnlocked(false);
        }
        else
        {
            UnlockedSegment.Content = "Unlocked";
            SetLockUiState(false);
            MatrixLockedBanner.Visibility = Visibility.Visible;
            MacroEditor.SetUnlocked(false);
        }
    }

    private async void ReadOnlySegment_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressReadOnlyChange || sender is not RadioButton rb || rb.IsChecked != true)
        {
            return;
        }

        bool nextReadOnly = rb == ReadOnlySegment;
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
                SetReadOnlyUiState(!nextReadOnly);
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

    private void ToolbarSegmentedItem_Click(object sender, RoutedEventArgs e)
    {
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
            _deviceEntries.Add(new DeviceEntry(dev.DisplayName, dev.Path, dev));
            DeviceComboBox.Items.Add(dev.DisplayName);
        }

        _deviceEntries.Add(new DeviceEntry("Virtual Test Keyboard (Mock)", MockOptionTag, null));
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
        _activeDeviceInfo = null;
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
            _activeDeviceInfo = entry.DeviceInfo;
            _currentSnapshot = activeOpened.Snapshot;
            _totalPhysicalMatrixKeys = activeOpened.Snapshot.Keys.Count(
                k => !k.IsDecal && k.Row.HasValue && k.Col.HasValue && !k.EncoderIndex.HasValue);
            _activeLayer = 0;
            _selectedKeyInfo = null;
            _testedMatrixKeys.Clear();
            _mockPressedKeys.Clear();
            _lastMatrixPressed.Clear();
            _lastMatrixTestedCount = -1;

            // Sync Read-Only control from Rust's authoritative state (ON for real USB, OFF for virtual).
            SetReadOnlyUiState(activeOpened.ReadOnly);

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
                IsMacLabelsActive);

            LightingEditor.SetSession(
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _selectedLayoutOptions,
                _sessionLock,
                IsReadOnlyActive,
                IsMacLabelsActive);

            DynamicEntriesView.SetSession(
                CurrentDynamicKind(),
                activeOpened.SessionId,
                activeOpened.Snapshot,
                _keycodeCatalog,
                _sessionLock,
                IsReadOnlyActive,
                IsMacLabelsActive);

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
            _activeDeviceInfo = null;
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
            }
        }
    }


    private void MacroEditor_UnlockRequested(object? sender, EventArgs e)
    {
        _ = RequestLockStateAsync(unlock: true);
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


    private void MainTab_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _isClosing || sender is not RadioButton selectedTab)
        {
            return;
        }

        bool isKeymap = selectedTab == TabKeymap;
        bool isMacros = selectedTab == TabMacros;
        bool isLighting = selectedTab == TabLighting;
        bool isDynamic = selectedTab == TabTapDance
            || selectedTab == TabCombos
            || selectedTab == TabKeyOverrides
            || selectedTab == TabAltRepeatKey;
        bool isQmkSettings = selectedTab == TabQmkSettings;
        bool isMatrix = selectedTab == TabMatrixTester;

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


    private DynamicEntryKind CurrentDynamicKind()
    {
        if (TabCombos.IsChecked == true)
        {
            return DynamicEntryKind.Combo;
        }
        if (TabKeyOverrides.IsChecked == true)
        {
            return DynamicEntryKind.KeyOverride;
        }
        if (TabAltRepeatKey.IsChecked == true)
        {
            return DynamicEntryKind.AltRepeatKey;
        }
        return DynamicEntryKind.TapDance;
    }


    private void SetLoading(bool isLoading, string message)
    {
        _isLoading = isLoading;
        LoadingOverlay.Visibility = isLoading ? Visibility.Visible : Visibility.Collapsed;
        LoadingText.Text = message;
        RefreshButton.IsEnabled = !isLoading;
        DeviceComboBox.IsEnabled = !isLoading;
        SideloadJsonButton.IsEnabled = !isLoading;
        AboutKeyboardButton.IsEnabled = !isLoading && _currentSnapshot is not null && _sessionId.HasValue;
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

    private sealed record DeviceEntry(string Label, string Path, DeviceInfoDto? DeviceInfo);
    public sealed record PaletteKeyItem(string DisplayLabel, string QmkId, string Tooltip, ushort Code);
}
