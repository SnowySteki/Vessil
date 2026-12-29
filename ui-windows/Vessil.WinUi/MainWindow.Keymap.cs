using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Vessil.WinUi.Controls;
using Vessil.WinUi.Native;

namespace Vessil.WinUi;

public sealed partial class MainWindow
{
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
            var button = new RadioButton
            {
                Content = layer.ToString(),
                GroupName = "KeymapLayers",
                Style = ThemeStyles.Get("SegmentedItemStyle"),
                MinWidth = 32,
                Padding = new Thickness(10, 0, 10, 0),
                IsChecked = layer == _activeLayer
            };
            ToolTipService.SetToolTip(button, $"Show Layer {layer}");
            button.Checked += (_, _) => SelectLayer(capturedLayer);
            LayerButtonsPanel.Children.Add(button);
        }
    }

    private void SelectLayer(int layer)
    {
        if (_activeLayer == layer)
        {
            return;
        }
        _activeLayer = layer;
        if (layer >= 0
            && layer < LayerButtonsPanel.Children.Count
            && LayerButtonsPanel.Children[layer] is RadioButton rb
            && rb.IsChecked != true)
        {
            rb.IsChecked = true;
        }
        KeyboardCanvas.SetLayer(layer);
    }

    private void BuildLayoutOptionsUi(KeyboardSnapshotDto snapshot)
    {
        LayoutOptionsPanel.Children.Clear();
        if (snapshot.LayoutOptions.Count == 0)
        {
            LayoutOptionsDivider.Visibility = Visibility.Collapsed;
            LayoutOptionsScrollViewer.Visibility = Visibility.Collapsed;
            return;
        }

        LayoutOptionsDivider.Visibility = Visibility.Visible;
        LayoutOptionsScrollViewer.Visibility = Visibility.Visible;
        foreach (LayoutOptionDto opt in snapshot.LayoutOptions)
        {
            int optIndex = opt.Index;
            int currentValue = _selectedLayoutOptions.GetValueOrDefault(optIndex, 0);

            if (opt.Choices.Count <= 2)
            {
                var row = new StackPanel
                {
                    Orientation = Orientation.Horizontal,
                    Spacing = 12,
                    VerticalAlignment = VerticalAlignment.Center
                };
                row.Children.Add(new TextBlock
                {
                    Text = opt.Name,
                    FontSize = 12,
                    VerticalAlignment = VerticalAlignment.Center,
                    Style = ThemeStyles.Get("SecondaryTextStyle")
                });
                var toggle = new ToggleSwitch
                {
                    IsOn = currentValue == 1,
                    OnContent = opt.Choices.Count > 1 ? opt.Choices[1] : "On",
                    OffContent = opt.Choices.Count > 0 ? opt.Choices[0] : "Off",
                    MinWidth = 0,
                    MinHeight = 0,
                    Padding = new Thickness(0),
                    FontSize = 12,
                    VerticalAlignment = VerticalAlignment.Center,
                    VerticalContentAlignment = VerticalAlignment.Center
                };
                AutomationProperties.SetName(toggle, opt.Name);
                toggle.Toggled += async (_, _) =>
                {
                    _selectedLayoutOptions[optIndex] = toggle.IsOn ? 1 : 0;
                    KeyboardCanvas.SetLayoutOptions(_selectedLayoutOptions);
                    MatrixCanvas.SetLayoutOptions(_selectedLayoutOptions);
                    LightingEditor.SetLayoutOptions(_selectedLayoutOptions);
                    await PersistLayoutOptionsIfEditableAsync();
                };
                row.Children.Add(toggle);
                LayoutOptionsPanel.Children.Add(row);
            }
            else
            {
                var row = new StackPanel
                {
                    Orientation = Orientation.Horizontal,
                    Spacing = 8,
                    VerticalAlignment = VerticalAlignment.Center
                };
                row.Children.Add(new TextBlock
                {
                    Text = opt.Name,
                    FontSize = 12,
                    VerticalAlignment = VerticalAlignment.Center,
                    Style = ThemeStyles.Get("SecondaryTextStyle")
                });
                var combo = new ComboBox
                {
                    Height = 30,
                    MinWidth = 120,
                    VerticalAlignment = VerticalAlignment.Center
                };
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
                        LightingEditor.SetLayoutOptions(_selectedLayoutOptions);
                        await PersistLayoutOptionsIfEditableAsync();
                    }
                };
                row.Children.Add(combo);
                LayoutOptionsPanel.Children.Add(row);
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
            var btn = new RadioButton
            {
                Content = cat.Name,
                GroupName = "PaletteCategories",
                Style = ThemeStyles.Get("CategoryTabStyle"),
                IsChecked = catId == _activeCategoryId,
                Tag = catId
            };
            btn.Click += (_, _) =>
            {
                _activeCategoryId = catId;
                if (!string.IsNullOrEmpty(PaletteSearchBox.Text))
                {
                    PaletteSearchBox.Text = string.Empty;
                }
                else
                {
                    RefreshPaletteItems();
                }
            };
            CategoryButtonsPanel.Children.Add(btn);
        }
    }

    private void RefreshPaletteItems()
    {
        bool useMac = IsMacLabelsActive;
        string query = (PaletteSearchBox.Text ?? string.Empty).Trim();
        CategoryButtonsPanel.Opacity = !string.IsNullOrEmpty(query) ? 0.55 : 1.0;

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

    // Keep the keycode grid pane locked to the sidebar's exact height so the card never grows or leaves empty space below the categories.
    private void CategoryButtonsPanel_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        double sidebarHeight = e.NewSize.Height;
        if (sidebarHeight > 0 && Math.Abs(PaletteScrollViewer.Height - sidebarHeight) > 0.5)
        {
            PaletteScrollViewer.Height = sidebarHeight;
        }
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

    private void OsLabelsSegment_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressOsLabelsChange || sender is not RadioButton rb || rb.IsChecked != true)
        {
            return;
        }
        bool useMac = rb == MacLabelsSegment;
        KeyboardCanvas.UseMacLabels = useMac;
        MacroEditor.SetUseMacLabels(useMac);
        DynamicEntriesView.SetUseMacLabels(useMac);
        LightingEditor.SetUseMacLabels(useMac);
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
            LightingEditor.UpdateSnapshot(_currentSnapshot);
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
    }

    private void UpdateSelectedKeyBanner(SelectedKeyInfo e)
    {
        string display = string.IsNullOrEmpty(e.Keycode.DisplayText)
            ? e.Keycode.QmkId
            : e.Keycode.DisplayText;
        SelectedKeyTitle.Text = $"{e.Kind}: {display}";
        SelectedKeySubtitle.Text = $"{e.Keycode.QmkId} (0x{e.Keycode.Code:X4}) · {e.SlotLabel} · Layer {_activeLayer}";
    }

}
