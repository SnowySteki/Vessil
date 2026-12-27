using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using VialNewUi.WinUi.Native;
using Windows.ApplicationModel.DataTransfer;

namespace VialNewUi.WinUi;

public sealed partial class MainWindow
{
    // Shows hardware and protocol details for the currently selected keyboard,
    // matching the "About <Keyboard>..." dialog from the original Vial app.
    private async void AboutKeyboardButton_Click(object sender, RoutedEventArgs e)
    {
        if (_currentSnapshot is null || _isLoading || _isClosing)
        {
            return;
        }

        KeyboardSnapshotDto snapshot = _currentSnapshot;
        DeviceInfoDto? deviceInfo = _activeDeviceInfo;
        bool isMock = _isMockSession;

        List<(string Label, string Value)> rows = BuildKeyboardInfoRows(snapshot, deviceInfo, isMock);

        try
        {
            ContentDialogResult result;
            using (IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog())
            {
                if (dialogScope is null)
                {
                    return;
                }

                var grid = new Grid
                {
                    ColumnSpacing = 16,
                    RowSpacing = 6,
                    MinWidth = 360
                };
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

                for (int i = 0; i < rows.Count; i++)
                {
                    grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

                    var labelText = new TextBlock
                    {
                        Text = rows[i].Label,
                        FontSize = 12,
                        Style = ThemeStyles.Get("SecondaryTextStyle"),
                        VerticalAlignment = VerticalAlignment.Top
                    };
                    Grid.SetRow(labelText, i);
                    Grid.SetColumn(labelText, 0);
                    grid.Children.Add(labelText);

                    var valueText = new TextBlock
                    {
                        Text = rows[i].Value,
                        FontSize = 12,
                        Style = ThemeStyles.Get("PrimaryTextStyle"),
                        IsTextSelectionEnabled = true,
                        TextWrapping = TextWrapping.Wrap,
                        VerticalAlignment = VerticalAlignment.Top
                    };
                    Grid.SetRow(valueText, i);
                    Grid.SetColumn(valueText, 1);
                    grid.Children.Add(valueText);
                }

                var scrollViewer = new ScrollViewer
                {
                    MaxHeight = 440,
                    VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                    HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                    Content = grid
                };

                var dialog = new ContentDialog
                {
                    Title = $"About {snapshot.Name}",
                    Content = scrollViewer,
                    PrimaryButtonText = "Copy Info",
                    CloseButtonText = "Close",
                    DefaultButton = ContentDialogButton.Close,
                    RequestedTheme = RootGrid.ActualTheme,
                    XamlRoot = RootGrid.XamlRoot
                };

                result = await dialog.ShowAsync();
            }

            if (result == ContentDialogResult.Primary)
            {
                try
                {
                    string plainText = string.Join(Environment.NewLine, rows.Select(r => $"{r.Label}: {r.Value}"));
                    var dataPackage = new DataPackage();
                    dataPackage.SetText(plainText);
                    Clipboard.SetContent(dataPackage);
                    StatusText.Text = "Copied keyboard info to clipboard.";
                }
                catch (Exception ex)
                {
                    AppLog.LogError("CopyKeyboardInfo", ex);
                    StatusText.Text = $"Could not copy keyboard info: {ex.Message}";
                }
            }
        }
        catch (Exception ex)
        {
            AppLog.LogError("AboutKeyboardDialog", ex);
            StatusText.Text = $"Could not open keyboard info dialog: {ex.Message}";
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private static List<(string Label, string Value)> BuildKeyboardInfoRows(
        KeyboardSnapshotDto snapshot,
        DeviceInfoDto? deviceInfo,
        bool isMock)
    {
        var rows = new List<(string Label, string Value)>
        {
            ("Keyboard", snapshot.Name)
        };

        if (!string.IsNullOrWhiteSpace(deviceInfo?.Manufacturer))
        {
            rows.Add(("Manufacturer", deviceInfo.Manufacturer));
        }

        rows.Add(("USB ID", deviceInfo is not null ? $"{deviceInfo.Vid:X4}:{deviceInfo.Pid:X4}" : "Virtual (Mock)"));

        if (!string.IsNullOrWhiteSpace(deviceInfo?.SerialNumber))
        {
            rows.Add(("Serial Number", deviceInfo.SerialNumber));
        }

        string connection = snapshot.IsSideloaded
            ? (isMock ? "VIA Sideloaded JSON (Virtual)" : "VIA Sideloaded JSON")
            : (isMock ? "Virtual Test Keyboard (Mock)" : "Vial USB HID");
        rows.Add(("Connection", connection));

        rows.Add(("VIA Protocol", $"v{snapshot.ViaProtocol}"));
        rows.Add(("Vial Protocol", snapshot.IsSideloaded ? "N/A (VIA sideloaded)" : $"v{snapshot.VialProtocol}"));
        rows.Add(("Vial UID", string.IsNullOrWhiteSpace(snapshot.KeyboardUid) ? "—" : snapshot.KeyboardUid));

        if (snapshot.DefinitionBytes > 0)
        {
            rows.Add(("Definition Size", $"{snapshot.DefinitionBytes:N0} bytes"));
        }

        int encoderCount = snapshot.Encoders.Count > 0 ? snapshot.Encoders[0].Count : 0;
        string encoderPart = encoderCount > 0
            ? $" · {encoderCount} {(encoderCount == 1 ? "encoder" : "encoders")}"
            : string.Empty;
        rows.Add(("Matrix & Layers", $"{snapshot.Rows} × {snapshot.Cols} · {snapshot.Layers} layers{encoderPart}"));

        rows.Add((
            "Macros",
            snapshot.MacroCount > 0
                ? $"{snapshot.MacroCount} slots ({snapshot.MacroUsedBytes} / {snapshot.MacroMemory} bytes)"
                : "Not supported"));
        rows.Add(("Tap Dance", snapshot.TapDanceCount > 0 ? $"{snapshot.TapDanceCount} slots" : "Not supported"));
        rows.Add(("Combos", snapshot.ComboCount > 0 ? $"{snapshot.ComboCount} slots" : "Not supported"));
        rows.Add(("Key Overrides", snapshot.KeyOverrideCount > 0 ? $"{snapshot.KeyOverrideCount} slots" : "Not supported"));
        rows.Add(("Alt Repeat Key", snapshot.AltRepeatKeyCount > 0 ? $"{snapshot.AltRepeatKeyCount} slots" : "Not supported"));

        var lightingParts = new List<string>();
        if (snapshot.Lighting.VialRgb is not null)
        {
            lightingParts.Add($"VialRGB (v{snapshot.Lighting.VialRgb.Version:X4})");
        }
        if (snapshot.Lighting.Rgblight is not null)
        {
            lightingParts.Add("QMK RGBLight");
        }
        if (snapshot.Lighting.Backlight is not null)
        {
            lightingParts.Add("QMK Backlight");
        }
        rows.Add(("Lighting", lightingParts.Count > 0 ? string.Join(", ", lightingParts) : "Not supported"));

        rows.Add((
            "QMK Settings",
            snapshot.SupportedQmkSettings.Count > 0
                ? $"Supported ({snapshot.SupportedQmkSettings.Count} settings)"
                : "Not supported"));

        rows.Add(("Security Lock", snapshot.IsSideloaded ? "N/A" : (snapshot.Unlocked ? "Unlocked" : "Locked")));

        return rows;
    }
}
