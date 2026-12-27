using System.Diagnostics;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Controls;
using VialNewUi.WinUi.Native;
using Windows.Graphics;

namespace VialNewUi.WinUi;

/// <summary>
/// Main Step 2B prototype window: tests WinUI 3 keyboard canvas rendering,
/// Mica/Acrylic system backdrops, DPI scaling, and live Rust FFI calls.
/// </summary>
public sealed partial class MainWindow : Window
{
    private const string MockOptionTag = "__mock__";

    private readonly Stopwatch _startupTimer;
    private readonly List<DeviceEntry> _deviceEntries = [];
    private readonly Dictionary<int, int> _selectedLayoutOptions = [];

    private KeyboardSnapshotDto? _currentSnapshot;
    private int _activeLayer;
    private bool _suppressDeviceChange;
    private bool _initialized;
    private double _startupMs;
    private XamlRoot? _subscribedXamlRoot;

    public MainWindow(Stopwatch startupTimer)
    {
        _startupTimer = startupTimer;
        InitializeComponent();

        // Enable native Windows 11 extended title bar and balanced default window size.
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.Resize(new SizeInt32(1280, 800));

        RootGrid.Loaded += RootGrid_Loaded;
        Closed += MainWindow_Closed;
    }

    private async void RootGrid_Loaded(object sender, RoutedEventArgs e)
    {
        if (_initialized)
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

        UpdatePerfHud();

        try
        {
            string coreVersion = await Task.Run(VialCoreClient.GetVersion);
            CoreVersionText.Text = $"vial_core v{coreVersion}";
        }
        catch (Exception ex)
        {
            CoreVersionText.Text = "vial_core unavailable";
            ShowError($"Could not load vial_core.dll: {ex.Message}");
            return;
        }

        await RefreshDevicesAsync(autoSelectHardware: true);
    }

    private void MainWindow_Closed(object sender, WindowEventArgs args)
    {
        RootGrid.Loaded -= RootGrid_Loaded;
        if (_subscribedXamlRoot is not null)
        {
            _subscribedXamlRoot.Changed -= XamlRoot_Changed;
            _subscribedXamlRoot = null;
        }
    }

    private void XamlRoot_Changed(XamlRoot sender, XamlRootChangedEventArgs args)
    {
        UpdatePerfHud();
    }

    private void UpdatePerfHud()
    {
        double ramMb = Process.GetCurrentProcess().WorkingSet64 / (1024.0 * 1024.0);
        double scalePercent = (_subscribedXamlRoot?.RasterizationScale ?? 1.0) * 100.0;
        PerfHudText.Text = $"Startup: {_startupMs:F0} ms | RAM: {ramMb:F0} MB | Scale: {scalePercent:F0}%";
    }

    private async void RefreshButton_Click(object sender, RoutedEventArgs e)
    {
        await RefreshDevicesAsync(autoSelectHardware: false);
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
            StatusText.Text = $"USB scan error: {ex.Message}";
        }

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

        int targetIndex = 0;
        if (!autoSelectHardware || usbDevices.Count == 0)
        {
            // Fall back to the virtual keyboard if no physical keyboard is connected.
            targetIndex = _deviceEntries.Count - 1;
        }
        else
        {
            int firstVial = usbDevices.FindIndex(d => d.IsVial && !d.IsBootloader);
            targetIndex = firstVial >= 0 ? firstVial : _deviceEntries.Count - 1;
        }

        DeviceComboBox.SelectedIndex = targetIndex;
        _suppressDeviceChange = false;

        await LoadSelectedDeviceAsync();
    }

    private async void DeviceComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressDeviceChange || !_initialized)
        {
            return;
        }
        await LoadSelectedDeviceAsync();
    }

    private async Task LoadSelectedDeviceAsync()
    {
        int idx = DeviceComboBox.SelectedIndex;
        if (idx < 0 || idx >= _deviceEntries.Count)
        {
            return;
        }

        DeviceEntry entry = _deviceEntries[idx];
        bool isMock = entry.Path == MockOptionTag;

        SetLoading(true, isMock ? "Loading virtual keyboard..." : $"Reading {entry.Label} (read-only)...");
        HideError();

        try
        {
            KeyboardSnapshotDto snapshot = isMock
                ? await Task.Run(VialCoreClient.InspectMock)
                : await Task.Run(() => VialCoreClient.InspectDeviceByPath(entry.Path));

            _currentSnapshot = snapshot;
            _activeLayer = 0;
            InitLayoutOptionValues(snapshot);
            BuildLayerButtons(snapshot.Layers);
            BuildLayoutOptionsUi(snapshot);
            UpdateLockBadge(snapshot);

            KeyboardMetaText.Text =
                $"{snapshot.Name} · {snapshot.Rows}×{snapshot.Cols} · VIA v{snapshot.ViaProtocol} / Vial v{snapshot.VialProtocol} · {snapshot.DefinitionBytes} B";
            SelectedKeyTitle.Text = "Click any key or rotary encoder above to inspect it.";
            SelectedKeySubtitle.Text = string.Empty;

            KeyboardCanvas.SetKeyboard(snapshot, _activeLayer, _selectedLayoutOptions);
            StatusText.Text = isMock
                ? "Loaded virtual keyboard (safe offline demo)."
                : $"Loaded {snapshot.Name} in read-only mode (no changes written).";
        }
        catch (Exception ex)
        {
            _currentSnapshot = null;
            KeyboardCanvas.SetKeyboard(null, 0, []);
            ShowError($"Could not read keyboard: {ex.Message}");
            StatusText.Text = "Failed to read selected keyboard.";
        }
        finally
        {
            SetLoading(false, string.Empty);
            UpdatePerfHud();
        }
    }

    private void InitLayoutOptionValues(KeyboardSnapshotDto snapshot)
    {
        _selectedLayoutOptions.Clear();
        uint packed = snapshot.LayoutOptionsValue ?? 0;

        // Vial packs layout options right-to-left (least-significant bits hold the last option).
        int bitOffset = 0;
        for (int i = snapshot.LayoutOptions.Count - 1; i >= 0; i--)
        {
            LayoutOptionDto opt = snapshot.LayoutOptions[i];
            int choiceCount = Math.Max(2, opt.Choices.Count);
            int bits = (int)Math.Ceiling(Math.Log2(choiceCount));
            uint mask = (1u << bits) - 1u;
            int selectedChoice = (int)((packed >> bitOffset) & mask);
            if (selectedChoice >= choiceCount)
            {
                selectedChoice = 0;
            }

            _selectedLayoutOptions[opt.Index] = selectedChoice;
            bitOffset += bits;
        }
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
                // Binary layout options use ToggleSwitch per design rules.
                var toggle = new ToggleSwitch
                {
                    Header = opt.Name,
                    IsOn = currentValue == 1,
                    OnContent = opt.Choices.Count > 1 ? opt.Choices[1] : "On",
                    OffContent = opt.Choices.Count > 0 ? opt.Choices[0] : "Off",
                    MinWidth = 120
                };
                toggle.Toggled += (_, _) =>
                {
                    _selectedLayoutOptions[optIndex] = toggle.IsOn ? 1 : 0;
                    KeyboardCanvas.SetLayoutOptions(_selectedLayoutOptions);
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
                    Foreground = Application.Current.Resources.TryGetValue("TextFillColorSecondaryBrush", out object? b) && b is Brush brush
                        ? brush
                        : new SolidColorBrush(Microsoft.UI.Colors.Gray)
                });
                var combo = new ComboBox { MinWidth = 140 };
                foreach (string choice in opt.Choices)
                {
                    combo.Items.Add(choice);
                }
                combo.SelectedIndex = Math.Clamp(currentValue, 0, Math.Max(0, opt.Choices.Count - 1));
                combo.SelectionChanged += (_, _) =>
                {
                    if (combo.SelectedIndex >= 0)
                    {
                        _selectedLayoutOptions[optIndex] = combo.SelectedIndex;
                        KeyboardCanvas.SetLayoutOptions(_selectedLayoutOptions);
                    }
                };
                stack.Children.Add(combo);
                LayoutOptionsPanel.Children.Add(stack);
            }
        }
    }

    private void UpdateLockBadge(KeyboardSnapshotDto snapshot)
    {
        if (snapshot.Unlocked)
        {
            LockBadgeText.Text = "Unlocked";
        }
        else if (snapshot.UnlockInProgress)
        {
            LockBadgeText.Text = "Unlocking…";
        }
        else
        {
            LockBadgeText.Text = "Locked (Safe)";
        }
    }

    private void KeyboardCanvas_KeySelected(object? sender, SelectedKeyInfo e)
    {
        string display = string.IsNullOrEmpty(e.Keycode.DisplayText)
            ? e.Keycode.QmkId
            : e.Keycode.DisplayText;
        SelectedKeyTitle.Text = $"{e.Kind}: {display}";
        SelectedKeySubtitle.Text = $"{e.Keycode.QmkId} (0x{e.Keycode.Code:X4}) · {e.SlotLabel} · Layer {_activeLayer}";
        UpdatePerfHud();
    }

    private void BackdropComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }

        switch (BackdropComboBox.SelectedIndex)
        {
            case 0:
                SystemBackdrop = new MicaBackdrop { Kind = MicaKind.Base };
                RootGrid.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
                break;
            case 1:
                SystemBackdrop = new MicaBackdrop { Kind = MicaKind.BaseAlt };
                RootGrid.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
                break;
            case 2:
                SystemBackdrop = new DesktopAcrylicBackdrop();
                RootGrid.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
                break;
            default:
                SystemBackdrop = null;
                RootGrid.Background = Application.Current.Resources.TryGetValue(
                    "ApplicationPageBackgroundThemeBrush",
                    out object? bg) && bg is Brush brush
                    ? brush
                    : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
                break;
        }

        UpdatePerfHud();
    }

    private void MainTabs_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (!_initialized || sender.SelectedItem is null)
        {
            return;
        }

        bool isKeymap = sender.SelectedItem == TabKeymap;
        KeymapView.Visibility = isKeymap ? Visibility.Visible : Visibility.Collapsed;
        PlaceholderView.Visibility = isKeymap ? Visibility.Collapsed : Visibility.Visible;

        if (!isKeymap)
        {
            PlaceholderTitle.Text = sender.SelectedItem.Text;
            PlaceholderDescription.Text =
                $"{sender.SelectedItem.Text} is planned for the next step (v1/v2) after this Step 2B keyboard canvas and blur prototype is checked.";
        }
    }

    private void SetLoading(bool isLoading, string message)
    {
        LoadingOverlay.Visibility = isLoading ? Visibility.Visible : Visibility.Collapsed;
        LoadingText.Text = message;
        RefreshButton.IsEnabled = !isLoading;
        DeviceComboBox.IsEnabled = !isLoading;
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
}
