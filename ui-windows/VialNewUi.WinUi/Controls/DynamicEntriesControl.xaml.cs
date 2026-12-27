using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using VialNewUi.WinUi.Native;

namespace VialNewUi.WinUi.Controls;

public enum DynamicEntryKind
{
    TapDance,
    Combo,
    KeyOverride,
    AltRepeatKey
}

/// <summary>
/// Shared Step 4B editor for Tap Dance, Combos, Key Overrides, and Alt Repeat Key slots.
/// </summary>
public sealed partial class DynamicEntriesControl : UserControl
{
    private static readonly (byte Bit, string Label)[] ModFlags =
    [
        (0x01, "LCtrl"),
        (0x02, "LShift"),
        (0x04, "LAlt"),
        (0x08, "LGui"),
        (0x10, "RCtrl"),
        (0x20, "RShift"),
        (0x40, "RAlt"),
        (0x80, "RGui")
    ];

    private static readonly (byte Mask, string Label, string Tip)[] KeyOverrideOptions =
    [
        (1 << 0, "Trigger Down", "Activate when the trigger key is pressed down."),
        (1 << 1, "Required Mod Down", "Activate when the required modifier is pressed down."),
        (1 << 2, "Negative Mod Up", "Activate when a negative modifier is released."),
        (1 << 3, "One Mod", "Require only one of the trigger modifiers to be held."),
        (1 << 4, "No Re-register Trigger", "Do not re-register the original trigger key on release."),
        (1 << 5, "Keep Active on Other Key", "Do not deactivate when another key is pressed.")
    ];

    private static readonly (byte Mask, string Label, string Tip)[] AltRepeatOptions =
    [
        (1 << 0, "Default to Alt Key", "Use this alternate key even without a prior match."),
        (1 << 1, "Bidirectional", "Apply the pair in both directions (A↔B)."),
        (1 << 2, "Ignore Mod Handedness", "Treat left and right modifiers identically.")
    ];

    private DynamicEntryKind _kind = DynamicEntryKind.TapDance;
    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private KeyboardSnapshotDto? _snapshot;
    private List<KeycodeCategoryDto> _catalog = [];
    private bool _isReadOnly;
    private bool _useMacLabels;
    private bool _isBusy;
    private int _selectedIndex;

    private TapDanceEntryDto? _draftTd;
    private ComboEntryDto? _draftCombo;
    private KeyOverrideEntryDto? _draftKo;
    private AltRepeatKeyEntryDto? _draftArep;

    public event EventHandler<string>? StatusMessage;

    public DynamicEntriesControl()
    {
        InitializeComponent();
    }

    public void SetSession(
        DynamicEntryKind kind,
        ulong sessionId,
        KeyboardSnapshotDto snapshot,
        List<KeycodeCategoryDto> catalog,
        SemaphoreSlim sessionLock,
        bool isReadOnly,
        bool useMacLabels)
    {
        _kind = kind;
        _sessionId = sessionId;
        _snapshot = snapshot;
        _catalog = catalog;
        _sessionLock = sessionLock;
        _isReadOnly = isReadOnly;
        _useMacLabels = useMacLabels;
        _selectedIndex = 0;

        RefreshView();
    }

    public void SwitchKind(DynamicEntryKind kind)
    {
        if (_kind == kind || _isBusy)
        {
            return;
        }
        _kind = kind;
        _selectedIndex = 0;
        RefreshView();
    }

    public void UpdateFromSnapshot(KeyboardSnapshotDto snapshot)
    {
        _snapshot = snapshot;
        RefreshView();
    }

    public void SetReadOnly(bool isReadOnly)
    {
        _isReadOnly = isReadOnly;
        UpdateSaveState();
    }

    public void SetUseMacLabels(bool useMacLabels)
    {
        _useMacLabels = useMacLabels;
        if (_snapshot is not null && SlotCount > 0)
        {
            RebuildSlotList();
            RebuildEditorFields();
        }
    }

    public void ClearSession()
    {
        _sessionId = null;
        _snapshot = null;
        SlotListPanel.Children.Clear();
        EditorFieldsPanel.Children.Clear();
        EditorGrid.Visibility = Visibility.Collapsed;
        UnsupportedCard.Visibility = Visibility.Visible;
        UnsupportedTitle.Text = "Not Connected";
        UnsupportedText.Text = "Connect or select a keyboard first.";
        UpdateSaveState();
    }

    private int SlotCount => _snapshot is null ? 0 : _kind switch
    {
        DynamicEntryKind.TapDance => _snapshot.TapDance.Count,
        DynamicEntryKind.Combo => _snapshot.Combos.Count,
        DynamicEntryKind.KeyOverride => _snapshot.KeyOverrides.Count,
        DynamicEntryKind.AltRepeatKey => _snapshot.AltRepeatKeys.Count,
        _ => 0
    };

    private void RefreshView()
    {
        if (_snapshot is null)
        {
            ClearSession();
            return;
        }

        int count = SlotCount;
        bool supported = count > 0;
        UnsupportedCard.Visibility = supported ? Visibility.Collapsed : Visibility.Visible;
        EditorGrid.Visibility = supported ? Visibility.Visible : Visibility.Collapsed;

        string featureName = FeatureName(_kind);
        SlotListHeader.Text = $"{featureName} Slots";
        if (!supported)
        {
            UnsupportedTitle.Text = $"{featureName} Not Available";
            UnsupportedText.Text = _snapshot.IsSideloaded
                ? "VIA sideloaded keyboards do not expose Vial dynamic entries."
                : $"{_snapshot.Name} does not report any {featureName} slots.";
            UpdateSaveState();
            return;
        }

        _selectedIndex = Math.Clamp(_selectedIndex, 0, count - 1);
        LoadDraftForSelected();
        RebuildSlotList();
        RebuildEditorFields();
        UpdateSaveState();
    }

    private void LoadDraftForSelected()
    {
        if (_snapshot is null || _selectedIndex < 0 || _selectedIndex >= SlotCount)
        {
            return;
        }
        _draftTd = null;
        _draftCombo = null;
        _draftKo = null;
        _draftArep = null;

        switch (_kind)
        {
            case DynamicEntryKind.TapDance:
                _draftTd = _snapshot.TapDance[_selectedIndex].Clone();
                break;
            case DynamicEntryKind.Combo:
                _draftCombo = _snapshot.Combos[_selectedIndex].Clone();
                break;
            case DynamicEntryKind.KeyOverride:
                _draftKo = _snapshot.KeyOverrides[_selectedIndex].Clone();
                break;
            case DynamicEntryKind.AltRepeatKey:
                _draftArep = _snapshot.AltRepeatKeys[_selectedIndex].Clone();
                break;
        }
    }

    private void RebuildSlotList()
    {
        SlotListPanel.Children.Clear();
        int count = SlotCount;
        for (int i = 0; i < count; i++)
        {
            int idx = i;
            var content = new StackPanel { Spacing = 2, HorizontalAlignment = HorizontalAlignment.Left };
            content.Children.Add(new TextBlock
            {
                Text = SlotTitle(i),
                FontSize = 14,
                FontWeight = FontWeights.SemiBold
            });
            content.Children.Add(new TextBlock
            {
                Text = SlotSummary(i),
                FontSize = 10,
                TextTrimming = TextTrimming.CharacterEllipsis,
                Style = ThemeStyles.Get("SecondaryTextStyle")
            });

            var btn = new ToggleButton
            {
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
                Padding = new Thickness(12, 8, 12, 8),
                CornerRadius = new CornerRadius(6),
                IsChecked = i == _selectedIndex,
                Content = content
            };
            btn.Click += (_, _) =>
            {
                if (_isBusy)
                {
                    return;
                }
                _selectedIndex = idx;
                LoadDraftForSelected();
                RebuildSlotList();
                RebuildEditorFields();
                UpdateSaveState();
            };
            btn.IsEnabled = !_isBusy;
            SlotListPanel.Children.Add(btn);
        }
    }

    private void RebuildEditorFields()
    {
        EditorFieldsPanel.Children.Clear();
        EditorTitle.Text = SlotTitle(_selectedIndex);

        switch (_kind)
        {
            case DynamicEntryKind.TapDance when _draftTd is not null:
                EditorSubtitle.Text = "Configure different actions for tap, hold, double-tap, and tap-then-hold.";
                FooterHintText.Text = $"Tip: Assign TD({_selectedIndex}) from the Tap Dance category on the Keymap tab.";
                BuildTapDanceFields(_draftTd);
                break;
            case DynamicEntryKind.Combo when _draftCombo is not null:
                EditorSubtitle.Text = "Press 2 to 4 trigger keys at the same time to output one keycode.";
                FooterHintText.Text = "Leave unused trigger slots as KC_NO.";
                BuildComboFields(_draftCombo);
                break;
            case DynamicEntryKind.KeyOverride when _draftKo is not null:
                EditorSubtitle.Text = "Replace a key + modifier combination with a different keycode.";
                FooterHintText.Text = "Example: Shift + Backspace → Delete.";
                BuildKeyOverrideFields(_draftKo);
                break;
            case DynamicEntryKind.AltRepeatKey when _draftArep is not null:
                EditorSubtitle.Text = "Define what the Alt Repeat key (QK_AREP) sends after pressing a key.";
                FooterHintText.Text = "Assign QK_AREP from Quantum & System on the Keymap tab.";
                BuildAltRepeatFields(_draftArep);
                break;
        }
    }

    private void BuildTapDanceFields(TapDanceEntryDto td)
    {
        EditorFieldsPanel.Children.Add(BuildKeyRow("On Tap", td.OnTap, k => td.OnTap = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("On Hold", td.OnHold, k => td.OnHold = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("On Double Tap", td.OnDoubleTap, k => td.OnDoubleTap = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("On Tap + Hold", td.OnTapHold, k => td.OnTapHold = k));

        var termBox = new NumberBox
        {
            Minimum = 0,
            Maximum = 10000,
            SmallChange = 10,
            LargeChange = 50,
            SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline,
            Value = td.TappingTerm,
            Width = 160
        };
        termBox.ValueChanged += (_, args) =>
        {
            if (double.IsNaN(args.NewValue))
            {
                return;
            }
            td.TappingTerm = (ushort)Math.Clamp(Math.Round(args.NewValue), 0, 10000);
            UpdateSaveState();
        };

        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, VerticalAlignment = VerticalAlignment.Center };
        row.Children.Add(new TextBlock
        {
            Text = "Tapping Term",
            Width = 160,
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center
        });
        row.Children.Add(termBox);
        row.Children.Add(new TextBlock
        {
            Text = "ms",
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Style = ThemeStyles.Get("SecondaryTextStyle")
        });
        EditorFieldsPanel.Children.Add(row);
    }

    private void BuildComboFields(ComboEntryDto combo)
    {
        EditorFieldsPanel.Children.Add(BuildKeyRow("Key 1", combo.Key1, k => combo.Key1 = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Key 2", combo.Key2, k => combo.Key2 = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Key 3 (optional)", combo.Key3, k => combo.Key3 = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Key 4 (optional)", combo.Key4, k => combo.Key4 = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Output Key", combo.Output, k => combo.Output = k));
    }

    private void BuildKeyOverrideFields(KeyOverrideEntryDto ko)
    {
        var enabled = new ToggleSwitch
        {
            Header = "Enabled",
            IsOn = (ko.Options & (1 << 7)) != 0,
            OnContent = "On",
            OffContent = "Off"
        };
        enabled.Toggled += (_, _) =>
        {
            ko.Options = enabled.IsOn ? (byte)(ko.Options | (1 << 7)) : (byte)(ko.Options & ~(1 << 7));
            UpdateSaveState();
        };
        EditorFieldsPanel.Children.Add(enabled);

        EditorFieldsPanel.Children.Add(BuildKeyRow("Trigger Key", ko.Trigger, k => ko.Trigger = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Replacement Key", ko.Replacement, k => ko.Replacement = k));

        // Active layers L0..L15
        int maxLayers = Math.Clamp((int)(_snapshot?.Layers ?? 16), 1, 16);
        var layerPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        for (int l = 0; l < maxLayers; l++)
        {
            int bit = l;
            var tb = new ToggleButton
            {
                Content = l.ToString(),
                MinWidth = 36,
                Padding = new Thickness(8, 4, 8, 4),
                IsChecked = (ko.Layers & (1 << bit)) != 0
            };
            tb.Click += (_, _) =>
            {
                ko.Layers = tb.IsChecked == true
                    ? (ushort)(ko.Layers | (1 << bit))
                    : (ushort)(ko.Layers & ~(1 << bit));
                UpdateSaveState();
            };
            layerPanel.Children.Add(tb);
        }
        EditorFieldsPanel.Children.Add(WrapLabeledRow("Active Layers", new ScrollViewer
        {
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Content = layerPanel
        }));

        EditorFieldsPanel.Children.Add(BuildModMaskRow("Trigger Mods", () => ko.TriggerMods, v => ko.TriggerMods = v));
        EditorFieldsPanel.Children.Add(BuildModMaskRow("Negative Mods", () => ko.NegativeModMask, v => ko.NegativeModMask = v));
        EditorFieldsPanel.Children.Add(BuildModMaskRow("Suppressed Mods", () => ko.SuppressedMods, v => ko.SuppressedMods = v));

        var optsStack = new StackPanel { Spacing = 8 };
        optsStack.Children.Add(new TextBlock { Text = "Options", FontSize = 12, FontWeight = FontWeights.SemiBold });
        foreach ((byte mask, string label, string tip) in KeyOverrideOptions)
        {
            var sw = new ToggleSwitch
            {
                Header = label,
                IsOn = (ko.Options & mask) != 0,
                OnContent = "On",
                OffContent = "Off"
            };
            ToolTipService.SetToolTip(sw, tip);
            sw.Toggled += (_, _) =>
            {
                ko.Options = sw.IsOn ? (byte)(ko.Options | mask) : (byte)(ko.Options & ~mask);
                UpdateSaveState();
            };
            optsStack.Children.Add(sw);
        }
        EditorFieldsPanel.Children.Add(optsStack);
    }

    private void BuildAltRepeatFields(AltRepeatKeyEntryDto arep)
    {
        var enabled = new ToggleSwitch
        {
            Header = "Enabled",
            IsOn = (arep.Options & (1 << 3)) != 0,
            OnContent = "On",
            OffContent = "Off"
        };
        enabled.Toggled += (_, _) =>
        {
            arep.Options = enabled.IsOn ? (byte)(arep.Options | (1 << 3)) : (byte)(arep.Options & ~(1 << 3));
            UpdateSaveState();
        };
        EditorFieldsPanel.Children.Add(enabled);

        EditorFieldsPanel.Children.Add(BuildKeyRow("Last Pressed Key", arep.Keycode, k => arep.Keycode = k));
        EditorFieldsPanel.Children.Add(BuildKeyRow("Alternate Key", arep.AltKeycode, k => arep.AltKeycode = k));
        EditorFieldsPanel.Children.Add(BuildModMaskRow("Allowed Mods", () => arep.AllowedMods, v => arep.AllowedMods = v));

        var optsStack = new StackPanel { Spacing = 8 };
        optsStack.Children.Add(new TextBlock { Text = "Options", FontSize = 12, FontWeight = FontWeights.SemiBold });
        foreach ((byte mask, string label, string tip) in AltRepeatOptions)
        {
            var sw = new ToggleSwitch
            {
                Header = label,
                IsOn = (arep.Options & mask) != 0,
                OnContent = "On",
                OffContent = "Off"
            };
            ToolTipService.SetToolTip(sw, tip);
            sw.Toggled += (_, _) =>
            {
                arep.Options = sw.IsOn ? (byte)(arep.Options | mask) : (byte)(arep.Options & ~mask);
                UpdateSaveState();
            };
            optsStack.Children.Add(sw);
        }
        EditorFieldsPanel.Children.Add(optsStack);
    }

    private FrameworkElement BuildKeyRow(string label, KeycodeLabelDto current, Action<KeycodeLabelDto> setter)
    {
        string display = current.Code == 0 ? "None (KC_NO)" : $"{(string.IsNullOrEmpty(current.Label) ? current.QmkId : current.Label)}   ({current.QmkId})";
        var btn = new Button
        {
            Content = display,
            MinWidth = 220,
            Padding = new Thickness(12, 8, 12, 8),
            HorizontalContentAlignment = HorizontalAlignment.Left
        };
        btn.Click += async (_, _) =>
        {
            try
            {
                if (_snapshot is null || _isBusy)
                {
                    return;
                }
                KeycodeLabelDto? picked = await KeycodePickerDialog.ShowAsync(
                    XamlRoot,
                    $"Choose {label}",
                    _catalog,
                    _snapshot.EffectiveKeycodeProtocol,
                    _useMacLabels,
                    current,
                    allowClear: true,
                    requestedTheme: ActualTheme);
                if (picked is not null && !_isBusy)
                {
                    setter(picked);
                    RebuildEditorFields();
                    UpdateSaveState();
                }
            }
            catch (Exception ex)
            {
                AppLog.LogError("DynamicKeyPicker", ex);
                StatusMessage?.Invoke(this, $"Could not open key picker: {ex.Message}");
            }
        };
        return WrapLabeledRow(label, btn);
    }

    private FrameworkElement BuildModMaskRow(string label, Func<byte> getter, Action<byte> setter)
    {
        var panel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        foreach ((byte bit, string modLabel) in ModFlags)
        {
            var tb = new ToggleButton
            {
                Content = modLabel,
                Padding = new Thickness(8, 4, 8, 4),
                IsChecked = (getter() & bit) != 0
            };
            tb.Click += (_, _) =>
            {
                byte next = tb.IsChecked == true ? (byte)(getter() | bit) : (byte)(getter() & ~bit);
                setter(next);
                UpdateSaveState();
            };
            panel.Children.Add(tb);
        }
        return WrapLabeledRow(label, new ScrollViewer
        {
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Content = panel
        });
    }

    private static FrameworkElement WrapLabeledRow(string label, FrameworkElement control)
    {
        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(160) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

        var lbl = new TextBlock
        {
            Text = label,
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center
        };
        Grid.SetColumn(lbl, 0);
        Grid.SetColumn(control, 1);
        grid.Children.Add(lbl);
        grid.Children.Add(control);
        return grid;
    }

    private void RevertButton_Click(object sender, RoutedEventArgs e)
    {
        LoadDraftForSelected();
        RebuildEditorFields();
        UpdateSaveState();
    }

    private async void SaveButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _snapshot is null || _isBusy || _isReadOnly)
        {
            return;
        }

        ulong expectedSid = _sessionId.Value;
        DynamicEntryKind savedKind = _kind;
        byte idx = (byte)_selectedIndex;
        TapDanceEntryDto? tdPayload = _draftTd?.Clone();
        ComboEntryDto? comboPayload = _draftCombo?.Clone();
        KeyOverrideEntryDto? koPayload = _draftKo?.Clone();
        AltRepeatKeyEntryDto? arepPayload = _draftArep?.Clone();

        _isBusy = true;
        UpdateSaveState();
        RebuildSlotList();

        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                if (_isReadOnly || _sessionId != expectedSid)
                {
                    return;
                }

                switch (savedKind)
                {
                    case DynamicEntryKind.TapDance when tdPayload is not null:
                        TapDanceEntryDto savedTd = await Task.Run(() => VialCoreClient.SetTapDance(expectedSid, idx, tdPayload));
                        if (_sessionId == expectedSid && _snapshot is not null)
                        {
                            _snapshot.TapDance[idx] = savedTd;
                            if (_kind == savedKind && _selectedIndex == idx)
                            {
                                _draftTd = savedTd.Clone();
                            }
                        }
                        break;
                    case DynamicEntryKind.Combo when comboPayload is not null:
                        ComboEntryDto savedCombo = await Task.Run(() => VialCoreClient.SetCombo(expectedSid, idx, comboPayload));
                        if (_sessionId == expectedSid && _snapshot is not null)
                        {
                            _snapshot.Combos[idx] = savedCombo;
                            if (_kind == savedKind && _selectedIndex == idx)
                            {
                                _draftCombo = savedCombo.Clone();
                            }
                        }
                        break;
                    case DynamicEntryKind.KeyOverride when koPayload is not null:
                        KeyOverrideEntryDto savedKo = await Task.Run(() => VialCoreClient.SetKeyOverride(expectedSid, idx, koPayload));
                        if (_sessionId == expectedSid && _snapshot is not null)
                        {
                            _snapshot.KeyOverrides[idx] = savedKo;
                            if (_kind == savedKind && _selectedIndex == idx)
                            {
                                _draftKo = savedKo.Clone();
                            }
                        }
                        break;
                    case DynamicEntryKind.AltRepeatKey when arepPayload is not null:
                        AltRepeatKeyEntryDto savedArep = await Task.Run(() => VialCoreClient.SetAltRepeatKey(expectedSid, idx, arepPayload));
                        if (_sessionId == expectedSid && _snapshot is not null)
                        {
                            _snapshot.AltRepeatKeys[idx] = savedArep;
                            if (_kind == savedKind && _selectedIndex == idx)
                            {
                                _draftArep = savedArep.Clone();
                            }
                        }
                        break;
                }
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_sessionId == expectedSid && _kind == savedKind)
            {
                RebuildSlotList();
                if (_selectedIndex == idx)
                {
                    RebuildEditorFields();
                }
                StatusMessage?.Invoke(this, $"Saved {FeatureName(savedKind)} slot {idx}.");
            }
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not save {FeatureName(savedKind)} slot {idx}: {ex.Message}");
        }
        finally
        {
            _isBusy = false;
            RebuildSlotList();
            UpdateSaveState();
        }
    }

    private void UpdateSaveState()
    {
        bool supported = _sessionId.HasValue && SlotCount > 0;
        bool canSave = supported && !_isReadOnly && !_isBusy;
        SaveButton.IsEnabled = canSave;
        RevertButton.IsEnabled = supported && !_isBusy;

        ToolTipService.SetToolTip(
            SaveTooltipWrapper,
            !supported
                ? "No editable slots available."
                : (_isReadOnly
                    ? "Turn off Read-Only Safety to write this slot to the keyboard."
                    : $"Write {SlotTitle(_selectedIndex)} to keyboard memory."));
    }

    private string SlotTitle(int idx) => _kind switch
    {
        DynamicEntryKind.TapDance => $"TD({idx})",
        DynamicEntryKind.Combo => $"Combo {idx}",
        DynamicEntryKind.KeyOverride => $"Override {idx}",
        DynamicEntryKind.AltRepeatKey => $"Alt Repeat {idx}",
        _ => $"Entry {idx}"
    };

    private string SlotSummary(int idx)
    {
        if (_snapshot is null || idx < 0 || idx >= SlotCount)
        {
            return "Empty";
        }
        return _kind switch
        {
            DynamicEntryKind.TapDance => _snapshot.TapDance[idx].OnTap.Code == 0 && _snapshot.TapDance[idx].OnHold.Code == 0
                ? "Empty"
                : $"{_snapshot.TapDance[idx].OnTap.QmkId} / {_snapshot.TapDance[idx].OnHold.QmkId}",
            DynamicEntryKind.Combo => _snapshot.Combos[idx].Output.Code == 0
                ? "Empty"
                : $"{_snapshot.Combos[idx].Key1.QmkId}+{_snapshot.Combos[idx].Key2.QmkId} → {_snapshot.Combos[idx].Output.QmkId}",
            DynamicEntryKind.KeyOverride => _snapshot.KeyOverrides[idx].Trigger.Code == 0
                ? "Empty"
                : $"{_snapshot.KeyOverrides[idx].Trigger.QmkId} → {_snapshot.KeyOverrides[idx].Replacement.QmkId}",
            DynamicEntryKind.AltRepeatKey => _snapshot.AltRepeatKeys[idx].Keycode.Code == 0
                ? "Empty"
                : $"{_snapshot.AltRepeatKeys[idx].Keycode.QmkId} → {_snapshot.AltRepeatKeys[idx].AltKeycode.QmkId}",
            _ => "Empty"
        };
    }

    private static string FeatureName(DynamicEntryKind kind) => kind switch
    {
        DynamicEntryKind.TapDance => "Tap Dance",
        DynamicEntryKind.Combo => "Combo",
        DynamicEntryKind.KeyOverride => "Key Override",
        DynamicEntryKind.AltRepeatKey => "Alt Repeat Key",
        _ => "Dynamic"
    };
}
