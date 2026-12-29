using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Vessil.WinUi.Native;
using Windows.System;

namespace Vessil.WinUi.Controls;

/// <summary>
/// Full Step 4A macro editor with slot list, Text/Tap/Down/Up/Delay step builder,
/// safe in-window keystroke recorder, live Rust EEPROM memory meter, and Save/Revert.
/// </summary>
public sealed partial class MacroEditorControl : UserControl
{
    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private KeyboardSnapshotDto? _snapshot;
    private List<KeycodeCategoryDto> _catalog = [];
    private List<List<MacroActionDto>> _savedMacros = [];
    private List<List<MacroActionDto>> _draftMacros = [];
    private List<int> _perMacroBytes = [];
    private readonly List<TextBlock> _slotTitleBlocks = [];
    private int _usedBytes;
    private int _totalBytes;
    private bool _fitsInMemory = true;

    private int _selectedSlot;
    private bool _isReadOnly;
    private bool _useMacLabels;
    private bool _isBusy;
    private bool _isUnlockBusy;
    private bool _isRecording;
    private bool _isDirty;

    private readonly DispatcherTimer _measureDebounceTimer;
    private UIElement? _keyCaptureHost;
    private readonly List<RecordedKeyEventDto> _recordedEvents = [];
    private readonly Stopwatch _recordStopwatch = new();
    private long _lastEventElapsedMs;

    public event EventHandler? UnlockRequested;
    public event EventHandler<MacroSaveResultDto>? MacrosSaved;
    public event EventHandler<string>? StatusMessage;

    public MacroEditorControl()
    {
        InitializeComponent();
        _measureDebounceTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(120) };
        _measureDebounceTimer.Tick += (_, _) =>
        {
            _measureDebounceTimer.Stop();
            RecomputeMemoryAndDirty();
            UpdateActionStates();
        };
    }

    /// <summary>
    /// Supplies the host window's root element used for safe in-window key recording
    /// (avoids global OS keyboard hooks).
    /// </summary>
    public void SetKeyCaptureHost(UIElement host)
    {
        StopRecordingIfActive();
        _keyCaptureHost = host;
    }

    public void SetSession(
        ulong sessionId,
        KeyboardSnapshotDto snapshot,
        List<KeycodeCategoryDto> catalog,
        SemaphoreSlim sessionLock,
        bool isReadOnly,
        bool useMacLabels)
    {
        StopRecordingIfActive();

        _sessionId = sessionId;
        _snapshot = snapshot;
        _catalog = catalog;
        _sessionLock = sessionLock;
        _isReadOnly = isReadOnly;
        _useMacLabels = useMacLabels;
        _selectedSlot = 0;

        _savedMacros = CloneMacros(snapshot.Macros);
        _draftMacros = CloneMacros(snapshot.Macros);

        bool supported = snapshot.MacroCount > 0 && snapshot.MacroMemory > 0;
        UnsupportedCard.Visibility = supported ? Visibility.Collapsed : Visibility.Visible;
        EditorCard.Visibility = supported ? Visibility.Visible : Visibility.Collapsed;

        if (!supported)
        {
            LockedBanner.Visibility = Visibility.Collapsed;
            UnsupportedText.Text = $"{snapshot.Name} does not report any macro slots or macro memory.";
            return;
        }

        RecomputeMemoryAndDirty();
        RebuildSlotList();
        RebuildStepsList();
        UpdateActionStates();
    }

    public void ClearSession()
    {
        _measureDebounceTimer.Stop();
        StopRecordingIfActive();
        _sessionId = null;
        _snapshot = null;
        _savedMacros.Clear();
        _draftMacros.Clear();
        _perMacroBytes.Clear();
        _usedBytes = 0;
        _totalBytes = 0;
        _fitsInMemory = true;
        _isDirty = false;

        SlotListPanel.Children.Clear();
        _slotTitleBlocks.Clear();
        StepsListPanel.Children.Clear();
        LockedBanner.Visibility = Visibility.Collapsed;
        UnsupportedCard.Visibility = Visibility.Visible;
        EditorCard.Visibility = Visibility.Collapsed;
        UnsupportedText.Text = "Connect or select a keyboard to edit macros.";
        UpdateActionStates();
    }

    public void SetReadOnly(bool isReadOnly)
    {
        _isReadOnly = isReadOnly;
        UpdateActionStates();
    }

    public void SetUnlocked(bool unlocked)
    {
        if (_snapshot is not null)
        {
            _snapshot.Unlocked = unlocked;
        }
        UpdateActionStates();
    }

    public void SetUnlockBusy(bool unlockBusy)
    {
        _isUnlockBusy = unlockBusy;
        UpdateActionStates();
    }

    public void SetUseMacLabels(bool useMacLabels)
    {
        _useMacLabels = useMacLabels;
        if (_snapshot is not null && _snapshot.MacroCount > 0)
        {
            RebuildStepsList();
        }
    }

    public void UpdateFromSnapshot(KeyboardSnapshotDto snapshot)
    {
        StopRecordingIfActive();
        _snapshot = snapshot;
        _savedMacros = CloneMacros(snapshot.Macros);
        _draftMacros = CloneMacros(snapshot.Macros);
        if (_selectedSlot >= _draftMacros.Count)
        {
            _selectedSlot = 0;
        }
        RecomputeMemoryAndDirty();
        RebuildSlotList();
        RebuildStepsList();
        UpdateActionStates();
    }

    public void StopRecordingIfActive()
    {
        if (!_isRecording)
        {
            return;
        }

        _isRecording = false;
        _recordStopwatch.Stop();
        if (_keyCaptureHost is not null)
        {
            _keyCaptureHost.PreviewKeyDown -= KeyCaptureHost_PreviewKeyDown;
            _keyCaptureHost.PreviewKeyUp -= KeyCaptureHost_PreviewKeyUp;
        }
        RecordingBanner.Visibility = Visibility.Collapsed;
        RecordButton.Content = "Record Keys";
        UpdateActionStates();
    }

    private bool SupportsDelays => _snapshot?.MacroSupportsDelays == true;
    private bool SupportsExtendedKeycodes => _snapshot?.MacroSupportsExtKeycodes == true;

    private void ScheduleDebouncedMeasure()
    {
        _isDirty = !AreMacrosEqual(_savedMacros, _draftMacros);
        _measureDebounceTimer.Stop();
        _measureDebounceTimer.Start();
    }

    private static List<List<MacroActionDto>> CloneMacros(List<List<MacroActionDto>> source) =>
        source.Select(slot => slot.Select(a => a.Clone()).ToList()).ToList();

    private void RecomputeMemoryAndDirty()
    {
        if (!_sessionId.HasValue || _snapshot is null || _snapshot.MacroCount == 0)
        {
            return;
        }

        _totalBytes = _snapshot.MacroMemory;
        _isDirty = !AreMacrosEqual(_savedMacros, _draftMacros);

        try
        {
            MacroMeasureResultDto measure = VialCoreClient.MeasureMacros(
                _snapshot.MacroCount,
                _snapshot.MacroMemory,
                _snapshot.EffectiveMacroProtocol,
                _draftMacros);
            _usedBytes = measure.UsedBytes;
            _totalBytes = measure.TotalBytes;
            _fitsInMemory = measure.Fits;
            _perMacroBytes = measure.PerMacroBytes;

            double pct = _totalBytes > 0
                ? Math.Clamp(_usedBytes * 100.0 / _totalBytes, 0.0, 100.0)
                : 0.0;
            MemoryProgressBar.Value = pct;
            MemoryProgressBar.Style = ThemeStyles.Get(_fitsInMemory ? "AccentProgressBarStyle" : "CriticalProgressBarStyle");
            MemoryText.Text = _fitsInMemory
                ? $"Memory: {_usedBytes} / {_totalBytes} bytes"
                : $"Memory EXCEEDED: {_usedBytes} / {_totalBytes} bytes";
            MemoryText.Style = ThemeStyles.Get(_fitsInMemory ? "PrimaryTextStyle" : "CriticalTextStyle");
        }
        catch (Exception ex)
        {
            _fitsInMemory = false;
            MemoryText.Text = $"Macro validation error: {ex.Message}";
            MemoryText.Style = ThemeStyles.Get("CriticalTextStyle");
            MemoryProgressBar.Style = ThemeStyles.Get("CriticalProgressBarStyle");
            MemoryProgressBar.Value = 100.0;
        }

        UpdateSlotHeader();
    }

    private static bool AreMacrosEqual(List<List<MacroActionDto>> a, List<List<MacroActionDto>> b)
    {
        if (a.Count != b.Count)
        {
            return false;
        }
        for (int i = 0; i < a.Count; i++)
        {
            if (!AreSlotActionsEqual(a[i], b[i]))
            {
                return false;
            }
        }
        return true;
    }

    private static bool AreSlotActionsEqual(List<MacroActionDto> a, List<MacroActionDto> b)
    {
        if (a.Count != b.Count)
        {
            return false;
        }
        for (int i = 0; i < a.Count; i++)
        {
            MacroActionDto x = a[i];
            MacroActionDto y = b[i];
            if (x.Type != y.Type || x.Text != y.Text || x.Ms != y.Ms)
            {
                return false;
            }
            int xc = x.Keycodes?.Count ?? 0;
            int yc = y.Keycodes?.Count ?? 0;
            if (xc != yc)
            {
                return false;
            }
            for (int k = 0; k < xc; k++)
            {
                if (x.Keycodes![k].Code != y.Keycodes![k].Code)
                {
                    return false;
                }
            }
        }
        return true;
    }

    private void RebuildSlotList()
    {
        SlotListPanel.Children.Clear();
        _slotTitleBlocks.Clear();
        for (int i = 0; i < _draftMacros.Count; i++)
        {
            int slotIndex = i;
            bool slotDirty = i < _savedMacros.Count && !AreSlotActionsEqual(_savedMacros[i], _draftMacros[i]);
            int stepCount = _draftMacros[i].Count;

            var content = new Grid { ColumnSpacing = 8 };
            content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var titleBlock = new TextBlock
            {
                Text = slotDirty ? $"M{i} *" : $"M{i}",
                FontSize = 12,
                VerticalAlignment = VerticalAlignment.Center
            };
            _slotTitleBlocks.Add(titleBlock);
            Grid.SetColumn(titleBlock, 0);
            content.Children.Add(titleBlock);

            var countBlock = new TextBlock
            {
                Text = stepCount == 1 ? "1 step" : $"{stepCount} steps",
                FontSize = 10,
                VerticalAlignment = VerticalAlignment.Center,
                Style = ThemeStyles.Get("SecondaryTextStyle")
            };
            Grid.SetColumn(countBlock, 1);
            content.Children.Add(countBlock);

            var btn = new RadioButton
            {
                GroupName = "MacroSlots",
                Style = ThemeStyles.Get("SidebarNavItemStyle"),
                IsChecked = i == _selectedSlot,
                IsEnabled = !_isRecording,
                Content = content
            };
            btn.Click += (_, _) => SelectSlot(slotIndex);
            SlotListPanel.Children.Add(btn);
        }
        UpdateSlotHeader();
    }

    private void UpdateSlotHeader()
    {
        if (_draftMacros.Count == 0 || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            SelectedSlotTitle.Text = "Macro";
            SelectedSlotMeta.Text = string.Empty;
            return;
        }

        bool dirty = _selectedSlot < _savedMacros.Count
            && !AreSlotActionsEqual(_savedMacros[_selectedSlot], _draftMacros[_selectedSlot]);
        int steps = _draftMacros[_selectedSlot].Count;
        int bytes = _selectedSlot < _perMacroBytes.Count ? _perMacroBytes[_selectedSlot] : 0;
        SelectedSlotTitle.Text = dirty ? $"Macro M{_selectedSlot} *" : $"Macro M{_selectedSlot}";
        SelectedSlotMeta.Text = $"{steps} {(steps == 1 ? "step" : "steps")} · {bytes} bytes";
    }

    private void SelectSlot(int slotIndex)
    {
        if (_isRecording || slotIndex < 0 || slotIndex >= _draftMacros.Count)
        {
            return;
        }
        _selectedSlot = slotIndex;
        RebuildSlotList();
        RebuildStepsList();
        UpdateActionStates();
    }

    private void RebuildStepsList()
    {
        StepsListPanel.Children.Clear();
        if (_draftMacros.Count == 0 || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            EmptyStepsText.Visibility = Visibility.Visible;
            return;
        }

        List<MacroActionDto> steps = _draftMacros[_selectedSlot];
        EmptyStepsText.Visibility = steps.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        for (int i = 0; i < steps.Count; i++)
        {
            StepsListPanel.Children.Add(BuildStepCard(steps[i], i, steps.Count));
        }
    }

    private Border BuildStepCard(MacroActionDto action, int index, int totalCount)
    {
        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(116) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        // Step type selector
        var typeCombo = new ComboBox
        {
            HorizontalAlignment = HorizontalAlignment.Stretch,
            VerticalAlignment = VerticalAlignment.Center
        };
        List<string> types = SupportsDelays
            ? ["text", "tap", "down", "up", "delay"]
            : ["text", "tap", "down", "up"];
        foreach (string t in types)
        {
            typeCombo.Items.Add(FormatActionTypeName(t));
        }
        int currentTypeIdx = Math.Max(0, types.IndexOf(action.Type));
        typeCombo.SelectedIndex = currentTypeIdx;
        typeCombo.SelectionChanged += (_, _) =>
        {
            if (typeCombo.SelectedIndex < 0)
            {
                return;
            }
            string nextType = types[typeCombo.SelectedIndex];
            if (nextType == action.Type)
            {
                return;
            }
            ChangeStepType(index, nextType);
        };
        Grid.SetColumn(typeCombo, 0);
        grid.Children.Add(typeCombo);

        // Step body editor
        FrameworkElement body = action.Type switch
        {
            "text" => BuildTextEditor(action),
            "delay" => BuildDelayEditor(action),
            _ => BuildKeySequenceEditor(action, index)
        };
        Grid.SetColumn(body, 1);
        grid.Children.Add(body);

        // Row controls: Up / Down / Delete
        var controls = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 4,
            VerticalAlignment = VerticalAlignment.Center
        };

        var upBtn = new Button
        {
            Content = "↑",
            Width = 32,
            Height = 32,
            Padding = new Thickness(0),
            IsEnabled = index > 0 && !_isBusy
        };
        upBtn.Click += (_, _) => MoveStep(index, -1);
        var upWrap = new Border { Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), Child = upBtn };
        ToolTipService.SetToolTip(upWrap, index > 0 ? "Move step up" : "Already the first step");

        var downBtn = new Button
        {
            Content = "↓",
            Width = 32,
            Height = 32,
            Padding = new Thickness(0),
            IsEnabled = index < totalCount - 1 && !_isBusy
        };
        downBtn.Click += (_, _) => MoveStep(index, 1);
        var downWrap = new Border { Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), Child = downBtn };
        ToolTipService.SetToolTip(downWrap, index < totalCount - 1 ? "Move step down" : "Already the last step");

        var deleteBtn = new Button
        {
            Content = "✕",
            Width = 32,
            Height = 32,
            Padding = new Thickness(0),
            IsEnabled = !_isBusy
        };
        ToolTipService.SetToolTip(deleteBtn, "Remove step");
        deleteBtn.Click += (_, _) => RemoveStep(index);

        controls.Children.Add(upWrap);
        controls.Children.Add(downWrap);
        controls.Children.Add(deleteBtn);
        Grid.SetColumn(controls, 2);
        grid.Children.Add(controls);

        return new Border
        {
            Padding = new Thickness(12, 8, 12, 8),
            CornerRadius = new CornerRadius(8),
            Style = ThemeStyles.Get("MacroStepCardStyle"),
            Child = grid
        };
    }

    private FrameworkElement BuildTextEditor(MacroActionDto action)
    {
        var box = new TextBox
        {
            Text = action.Text ?? string.Empty,
            PlaceholderText = "Text to type...",
            IsEnabled = !_isBusy,
            VerticalAlignment = VerticalAlignment.Center
        };
        box.TextChanged += (_, _) =>
        {
            action.Text = box.Text;
            // Debounce EEPROM measurement while typing so rapid keystrokes never hitch.
            ScheduleDebouncedMeasure();
            UpdateActionStates();
        };
        return box;
    }

    private FrameworkElement BuildDelayEditor(MacroActionDto action)
    {
        var panel = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 8,
            VerticalAlignment = VerticalAlignment.Center
        };
        var num = new NumberBox
        {
            Style = ThemeStyles.Get("UnifiedStepperStyle"),
            Minimum = 0,
            Maximum = 64000,
            SmallChange = 10,
            LargeChange = 100,
            Value = action.Ms ?? 0
        };
        AutomationProperties.SetName(num, "Delay in milliseconds");
        num.ValueChanged += (_, args) =>
        {
            if (double.IsNaN(args.NewValue))
            {
                return;
            }
            uint clamped = (uint)Math.Clamp(Math.Round(args.NewValue), 0, 64000);
            if (action.Ms != clamped)
            {
                action.Ms = clamped;
                OnDraftChanged(rebuildSlots: false);
            }
        };
        panel.Children.Add(num);
        panel.Children.Add(new TextBlock
        {
            Text = "ms",
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Style = ThemeStyles.Get("SecondaryTextStyle")
        });
        return panel;
    }

    private FrameworkElement BuildKeySequenceEditor(MacroActionDto action, int stepIndex)
    {
        var panel = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 6,
            VerticalAlignment = VerticalAlignment.Center
        };

        var chipClick = async (int? kIdx) =>
        {
            try
            {
                await PickKeyForStepAsync(stepIndex, kIdx);
            }
            catch (Exception ex)
            {
                AppLog.LogError("MacroKeyPicker", ex);
                StatusMessage?.Invoke(this, $"Could not open key picker: {ex.Message}");
            }
        };

        List<KeycodeLabelDto> keys = action.Keycodes ??= [];
        for (int k = 0; k < keys.Count; k++)
        {
            int keyIndex = k;
            KeycodeLabelDto kc = keys[k];
            string display = kc.GetDisplayLabel(_useMacLabels);
            if (string.IsNullOrEmpty(display))
            {
                display = kc.QmkId;
            }

            var chip = new Button
            {
                Content = display,
                Padding = new Thickness(10, 4, 10, 4),
                CornerRadius = new CornerRadius(6),
                IsEnabled = !_isBusy
            };
            ToolTipService.SetToolTip(chip, $"{kc.QmkId} (0x{kc.Code:X4}) — click to change or remove");
            chip.Click += (_, _) => _ = chipClick(keyIndex);
            panel.Children.Add(chip);
        }

        var addKeyBtn = new Button
        {
            Content = "+ Key",
            Padding = new Thickness(10, 4, 10, 4),
            CornerRadius = new CornerRadius(6),
            IsEnabled = !_isBusy
        };
        addKeyBtn.Click += (_, _) => _ = chipClick(null);
        panel.Children.Add(addKeyBtn);

        return new ScrollViewer
        {
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Content = panel
        };
    }

    private async Task PickKeyForStepAsync(int stepIndex, int? keyIndex)
    {
        if (_snapshot is null || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            return;
        }
        List<MacroActionDto> steps = _draftMacros[_selectedSlot];
        if (stepIndex < 0 || stepIndex >= steps.Count)
        {
            return;
        }
        List<KeycodeLabelDto> keys = steps[stepIndex].Keycodes ??= [];
        KeycodeLabelDto? existing = keyIndex.HasValue && keyIndex.Value < keys.Count
            ? keys[keyIndex.Value]
            : null;

        using IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog();
        if (dialogScope is null)
        {
            return;
        }

        uint protocol = _snapshot.EffectiveKeycodeProtocol;
        bool allowExt = SupportsExtendedKeycodes;

        var searchBox = new TextBox
        {
            PlaceholderText = allowExt
                ? "Search keycodes (or type QMK code below)..."
                : "Search basic keycodes (Vial v5+ needed for 16-bit keys)..."
        };
        var list = new ListView
        {
            Height = 240,
            SelectionMode = ListViewSelectionMode.Single
        };
        var rawInput = new TextBox
        {
            PlaceholderText = "Raw QMK code (e.g. KC_A, KC_ENT, LCTL(KC_C))",
            Text = existing?.QmkId ?? string.Empty
        };
        var previewText = new TextBlock
        {
            FontSize = 12,
            Text = existing is null
                ? "Choose a key above or enter a QMK keycode."
                : $"Selected: {existing.QmkId} (0x{existing.Code:X4})",
            Style = ThemeStyles.Get("SecondaryTextStyle")
        };

        List<KeycodeEntryDto> allKeys = _catalog
            .SelectMany(c => c.Keycodes)
            .Where(k => k.Code != 0 && (allowExt || k.Code < 256))
            .ToList();

        KeycodeLabelDto? chosen = existing;
        bool suppressTextSync = false;

        void PopulateList(string query)
        {
            list.Items.Clear();
            string q = query.Trim();
            IEnumerable<KeycodeEntryDto> matches = string.IsNullOrEmpty(q)
                ? allKeys.Take(120)
                : allKeys.Where(k =>
                    k.QmkId.Contains(q, StringComparison.OrdinalIgnoreCase)
                    || k.GetDisplayLabel(_useMacLabels).Contains(q, StringComparison.OrdinalIgnoreCase)
                    || k.Aliases.Any(a => a.Contains(q, StringComparison.OrdinalIgnoreCase))).Take(120);

            foreach (KeycodeEntryDto entry in matches)
            {
                list.Items.Add(new KeyPickerOption(entry, _useMacLabels));
            }
        }

        PopulateList(string.Empty);
        searchBox.TextChanged += (_, _) => PopulateList(searchBox.Text);

        list.SelectionChanged += (_, _) =>
        {
            if (list.SelectedItem is KeyPickerOption opt)
            {
                chosen = new KeycodeLabelDto
                {
                    Code = opt.Entry.Code,
                    QmkId = opt.Entry.QmkId,
                    Label = opt.Entry.GetDisplayLabel(_useMacLabels)
                };
                suppressTextSync = true;
                rawInput.Text = opt.Entry.QmkId;
                suppressTextSync = false;
                previewText.Text = $"Selected: {chosen.QmkId} (0x{chosen.Code:X4})";
            }
        };

        rawInput.TextChanged += (_, _) =>
        {
            if (suppressTextSync)
            {
                return;
            }
            try
            {
                KeycodeLabelDto parsed = VialCoreClient.ParseKeycodeForProtocol(rawInput.Text, protocol);
                if (parsed.Code == 0)
                {
                    chosen = null;
                    previewText.Text = "KC_NO cannot be used inside a macro.";
                    return;
                }
                if (!allowExt && parsed.Code >= 256)
                {
                    chosen = null;
                    previewText.Text = $"Extended keycodes require Vial v5+ (this keyboard is v{protocol}).";
                    return;
                }
                chosen = parsed;
                previewText.Text = $"Selected: {parsed.QmkId} (0x{parsed.Code:X4})";
            }
            catch (Exception ex)
            {
                chosen = null;
                previewText.Text = ex.Message;
            }
        };

        var panel = new StackPanel { Spacing = 8, Width = 440 };
        panel.Children.Add(searchBox);
        panel.Children.Add(list);
        panel.Children.Add(rawInput);
        panel.Children.Add(previewText);

        var dialog = new ContentDialog
        {
            Title = existing is null ? "Add Macro Key" : "Edit Macro Key",
            Content = panel,
            PrimaryButtonText = "Apply",
            SecondaryButtonText = existing is null ? null : "Remove Key",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
            IsPrimaryButtonEnabled = chosen is not null,
            RequestedTheme = ActualTheme,
            XamlRoot = XamlRoot
        };

        list.SelectionChanged += (_, _) => dialog.IsPrimaryButtonEnabled = chosen is not null;
        rawInput.TextChanged += (_, _) => dialog.IsPrimaryButtonEnabled = chosen is not null;

        ContentDialogResult result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Secondary && keyIndex.HasValue && keyIndex.Value < keys.Count)
        {
            keys.RemoveAt(keyIndex.Value);
            OnDraftChanged(rebuildSlots: false);
            RebuildStepsList();
        }
        else if (result == ContentDialogResult.Primary && chosen is not null)
        {
            if (keyIndex.HasValue && keyIndex.Value < keys.Count)
            {
                keys[keyIndex.Value] = chosen;
            }
            else
            {
                keys.Add(chosen);
            }
            OnDraftChanged(rebuildSlots: false);
            RebuildStepsList();
        }
    }

    private void ChangeStepType(int index, string nextType)
    {
        List<MacroActionDto> steps = _draftMacros[_selectedSlot];
        if (index < 0 || index >= steps.Count)
        {
            return;
        }
        MacroActionDto current = steps[index];
        steps[index] = nextType switch
        {
            "text" => new MacroActionDto { Type = "text", Text = string.Empty },
            "delay" => new MacroActionDto { Type = "delay", Ms = 100 },
            _ => new MacroActionDto
            {
                Type = nextType,
                Keycodes = current.Keycodes ?? []
            }
        };
        OnDraftChanged(rebuildSlots: true);
        RebuildStepsList();
    }

    private void MoveStep(int index, int offset)
    {
        List<MacroActionDto> steps = _draftMacros[_selectedSlot];
        int target = index + offset;
        if (index < 0 || index >= steps.Count || target < 0 || target >= steps.Count)
        {
            return;
        }
        (steps[index], steps[target]) = (steps[target], steps[index]);
        OnDraftChanged(rebuildSlots: false);
        RebuildStepsList();
    }

    private void RemoveStep(int index)
    {
        List<MacroActionDto> steps = _draftMacros[_selectedSlot];
        if (index < 0 || index >= steps.Count)
        {
            return;
        }
        steps.RemoveAt(index);
        OnDraftChanged(rebuildSlots: true);
        RebuildStepsList();
    }

    private void AddTextButton_Click(object sender, RoutedEventArgs e)
    {
        AddStep(new MacroActionDto { Type = "text", Text = string.Empty });
    }

    private void AddTapButton_Click(object sender, RoutedEventArgs e)
    {
        AddStep(new MacroActionDto
        {
            Type = "tap",
            Keycodes = [new KeycodeLabelDto { Code = 0x0028, QmkId = "KC_ENT", Label = "Enter" }]
        });
    }

    private void AddDownButton_Click(object sender, RoutedEventArgs e)
    {
        AddStep(new MacroActionDto
        {
            Type = "down",
            Keycodes = [new KeycodeLabelDto { Code = 0x00E0, QmkId = "KC_LCTL", Label = "LCtrl" }]
        });
    }

    private void AddUpButton_Click(object sender, RoutedEventArgs e)
    {
        AddStep(new MacroActionDto
        {
            Type = "up",
            Keycodes = [new KeycodeLabelDto { Code = 0x00E0, QmkId = "KC_LCTL", Label = "LCtrl" }]
        });
    }

    private void AddDelayButton_Click(object sender, RoutedEventArgs e)
    {
        if (!SupportsDelays)
        {
            return;
        }
        AddStep(new MacroActionDto { Type = "delay", Ms = 100 });
    }

    private void ClearSlotButton_Click(object sender, RoutedEventArgs e)
    {
        if (_draftMacros.Count == 0 || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            return;
        }
        _draftMacros[_selectedSlot].Clear();
        OnDraftChanged(rebuildSlots: true);
        RebuildStepsList();
    }

    private void AddStep(MacroActionDto step)
    {
        if (_draftMacros.Count == 0 || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            return;
        }
        _draftMacros[_selectedSlot].Add(step);
        OnDraftChanged(rebuildSlots: true);
        RebuildStepsList();
    }

    private void OnDraftChanged(bool rebuildSlots)
    {
        RecomputeMemoryAndDirty();
        if (rebuildSlots)
        {
            RebuildSlotList();
        }
        else if (_selectedSlot >= 0 && _selectedSlot < _slotTitleBlocks.Count)
        {
            bool slotDirty = _selectedSlot < _savedMacros.Count
                && !AreSlotActionsEqual(_savedMacros[_selectedSlot], _draftMacros[_selectedSlot]);
            _slotTitleBlocks[_selectedSlot].Text = slotDirty ? $"M{_selectedSlot} *" : $"M{_selectedSlot}";
        }
        UpdateActionStates();
    }

    private void RecordButton_Click(object sender, RoutedEventArgs e)
    {
        if (_isRecording)
        {
            FinishRecording();
            return;
        }

        if (_keyCaptureHost is null || !_sessionId.HasValue || _draftMacros.Count == 0)
        {
            StatusMessage?.Invoke(this, "Select a keyboard macro slot before recording.");
            return;
        }

        _recordedEvents.Clear();
        _lastEventElapsedMs = 0;
        _recordStopwatch.Restart();
        _isRecording = true;

        _keyCaptureHost.PreviewKeyDown += KeyCaptureHost_PreviewKeyDown;
        _keyCaptureHost.PreviewKeyUp += KeyCaptureHost_PreviewKeyUp;

        RecordingCountText.Text = "0 events";
        RecordingBanner.Visibility = Visibility.Visible;
        RecordButton.Content = "Stop Recording";
        UpdateActionStates();
        StatusMessage?.Invoke(this, $"Recording keystrokes into M{_selectedSlot} (window-only — no global hooks).");
    }

    private void StopRecordingButton_Click(object sender, RoutedEventArgs e)
    {
        FinishRecording();
    }

    private async void FinishRecording()
    {
        if (!_isRecording)
        {
            return;
        }

        StopRecordingIfActive();

        if (_snapshot is null || _recordedEvents.Count == 0 || _selectedSlot < 0 || _selectedSlot >= _draftMacros.Count)
        {
            _recordedEvents.Clear();
            StatusMessage?.Invoke(this, "Recording stopped (no keystrokes captured).");
            return;
        }

        List<RecordedKeyEventDto> snapshotEvents = [.. _recordedEvents];
        _recordedEvents.Clear();
        uint kcProto = _snapshot.EffectiveKeycodeProtocol;
        uint macroProto = _snapshot.EffectiveMacroProtocol;
        int slot = _selectedSlot;
        bool append = RecordAppendToggle.IsOn;
        bool includeDelays = SupportsDelays && RecordDelaysToggle.IsOn;

        try
        {
            List<MacroActionDto> optimized = await Task.Run(() =>
                VialCoreClient.OptimizeMacroEvents(kcProto, macroProto, snapshotEvents, includeDelays));

            if (slot < 0 || slot >= _draftMacros.Count)
            {
                return;
            }
            if (!append)
            {
                _draftMacros[slot].Clear();
            }
            _draftMacros[slot].AddRange(optimized);

            OnDraftChanged(rebuildSlots: true);
            RebuildStepsList();
            StatusMessage?.Invoke(this, $"Recorded {optimized.Count} macro {(optimized.Count == 1 ? "step" : "steps")} into M{slot}.");
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not process recorded keys: {ex.Message}");
        }
    }

    private void KeyCaptureHost_PreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (!_isRecording)
        {
            return;
        }

        e.Handled = true;
        // Skip OS key-repeat events while a key is held down.
        if (e.KeyStatus.WasKeyDown)
        {
            return;
        }

        ushort? qmkCode = MapVirtualKeyToQmk(e.Key, e.KeyStatus.ScanCode, e.KeyStatus.IsExtendedKey);
        if (!qmkCode.HasValue)
        {
            return;
        }

        AppendRecordedEvent(qmkCode.Value, isDown: true);
    }

    private void KeyCaptureHost_PreviewKeyUp(object sender, KeyRoutedEventArgs e)
    {
        if (!_isRecording)
        {
            return;
        }

        e.Handled = true;
        ushort? qmkCode = MapVirtualKeyToQmk(e.Key, e.KeyStatus.ScanCode, e.KeyStatus.IsExtendedKey);
        if (!qmkCode.HasValue)
        {
            return;
        }

        AppendRecordedEvent(qmkCode.Value, isDown: false);
    }

    private void AppendRecordedEvent(ushort qmkCode, bool isDown)
    {
        long now = _recordStopwatch.ElapsedMilliseconds;
        uint? delayMs = null;
        if (_recordedEvents.Count > 0)
        {
            long delta = Math.Max(0, now - _lastEventElapsedMs);
            delayMs = (uint)Math.Min(delta, 64000);
        }
        _lastEventElapsedMs = now;

        _recordedEvents.Add(new RecordedKeyEventDto
        {
            Keycode = qmkCode,
            IsDown = isDown,
            DelayMs = delayMs
        });
        RecordingCountText.Text = _recordedEvents.Count == 1
            ? "1 event"
            : $"{_recordedEvents.Count} events";
    }

    private async void SaveButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _snapshot is null || _isBusy || _isRecording)
        {
            return;
        }
        if (_isReadOnly)
        {
            StatusMessage?.Invoke(this, "Read-Only Safety is ON — turn it off to save macros.");
            return;
        }
        if (!_snapshot.Unlocked)
        {
            StatusMessage?.Invoke(this, "Unlock the keyboard before saving macros.");
            return;
        }
        if (!_fitsInMemory)
        {
            StatusMessage?.Invoke(this, "Macros exceed this keyboard's memory limit.");
            return;
        }

        ulong sid = _sessionId.Value;
        List<List<MacroActionDto>> payload = CloneMacros(_draftMacros);

        _isBusy = true;
        UpdateActionStates();
        RebuildStepsList();

        try
        {
            MacroSaveResultDto result;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isReadOnly || _sessionId != sid)
                {
                    return;
                }
                result = await Task.Run(() => VialCoreClient.SetMacros(sid, payload));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_sessionId != sid)
            {
                return;
            }

            _savedMacros = CloneMacros(result.Macros);
            _draftMacros = CloneMacros(result.Macros);
            RecomputeMemoryAndDirty();
            RebuildSlotList();
            RebuildStepsList();
            MacrosSaved?.Invoke(this, result);
            StatusMessage?.Invoke(this, $"Saved macros ({result.UsedBytes} / {result.TotalBytes} bytes).");
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not save macros: {ex.Message}");
        }
        finally
        {
            _isBusy = false;
            RebuildStepsList();
            UpdateActionStates();
        }
    }

    private async void RevertButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _isBusy || _isRecording)
        {
            return;
        }

        ulong sid = _sessionId.Value;
        _isBusy = true;
        UpdateActionStates();

        try
        {
            MacroSaveResultDto result;
            await _sessionLock.WaitAsync();
            try
            {
                result = await Task.Run(() => VialCoreClient.ReloadMacros(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_sessionId != sid)
            {
                return;
            }

            _savedMacros = CloneMacros(result.Macros);
            _draftMacros = CloneMacros(result.Macros);
            RecomputeMemoryAndDirty();
            RebuildSlotList();
            RebuildStepsList();
            StatusMessage?.Invoke(this, $"Reverted macros from keyboard ({result.UsedBytes} / {result.TotalBytes} bytes).");
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not reload macros: {ex.Message}");
        }
        finally
        {
            _isBusy = false;
            UpdateActionStates();
        }
    }

    private void UnlockButton_Click(object sender, RoutedEventArgs e)
    {
        UnlockRequested?.Invoke(this, EventArgs.Empty);
    }

    private void UpdateActionStates()
    {
        bool hasSession = _sessionId.HasValue && _snapshot is not null && _snapshot.MacroCount > 0;
        bool unlocked = _snapshot?.Unlocked == true;

        LockedBanner.Visibility = hasSession && !unlocked ? Visibility.Visible : Visibility.Collapsed;
        UnlockButton.IsEnabled = hasSession && !_isReadOnly && !_isBusy && !_isUnlockBusy;
        ToolTipService.SetToolTip(
            UnlockTooltipWrapper,
            _isReadOnly
                ? "Turn off Read-Only Safety to unlock this keyboard."
                : "Start the Vial security unlock sequence.");

        bool delaysOk = SupportsDelays;
        AddDelayButton.IsEnabled = hasSession && delaysOk && !_isRecording;
        ToolTipService.SetToolTip(
            AddDelayTooltipWrapper,
            delaysOk
                ? "Add a pause (in milliseconds) between steps."
                : "Macro delays require Vial protocol v2 or newer.");

        RecordDelaysToggle.IsEnabled = hasSession && delaysOk && !_isRecording;
        ToolTipService.SetToolTip(
            RecordDelaysTooltipWrapper,
            delaysOk
                ? "Record pauses between keystrokes as Delay steps."
                : "Macro delays require Vial protocol v2 or newer.");

        RecordAppendToggle.IsEnabled = hasSession && !_isRecording;
        RecordButton.IsEnabled = hasSession && !_isBusy;
        ClearSlotButton.IsEnabled = hasSession && !_isRecording && !_isBusy;
        RevertButton.IsEnabled = hasSession && !_isRecording && !_isBusy;

        bool canSave = hasSession && !_isReadOnly && unlocked && _isDirty && _fitsInMemory && !_isRecording && !_isBusy;
        SaveButton.IsEnabled = canSave;

        string saveTip = !hasSession
            ? "Connect or select a keyboard first."
            : (_isRecording
                ? "Stop recording before saving macros."
                : (_isReadOnly
                    ? "Turn off Read-Only Safety to write macros to the keyboard."
                    : (!unlocked
                        ? "Unlock the keyboard before saving macros."
                        : (!_fitsInMemory
                            ? $"Macros use {_usedBytes} / {_totalBytes} bytes — shorten them to fit."
                            : (!_isDirty
                                ? "No unsaved macro changes."
                                : "Write all macro slots to keyboard memory.")))));
        ToolTipService.SetToolTip(SaveTooltipWrapper, saveTip);
    }

    private static string FormatActionTypeName(string type) => type switch
    {
        "text" => "Text",
        "tap" => "Tap",
        "down" => "Down",
        "up" => "Up",
        "delay" => "Delay",
        _ => type
    };

    /// <summary>
    /// Maps physical PS/2 Set-1 scan codes (layout-independent for non-US keyboards) first,
    /// falling back to Windows VirtualKey values when a scan code is unavailable.
    /// </summary>
    private static ushort? MapVirtualKeyToQmk(VirtualKey key, uint scanCode, bool isExtended)
    {
        if (scanCode != 0)
        {
            ushort? fromScan = MapScanCodeSet1ToQmk(scanCode, isExtended);
            if (fromScan.HasValue)
            {
                return fromScan;
            }
        }

        // Fallback: Letters A-Z (VirtualKey 0x41..0x5A -> KC_A 0x04..0x1D)
        if (key is >= VirtualKey.A and <= VirtualKey.Z)
        {
            return (ushort)(0x0004 + (key - VirtualKey.A));
        }

        // Top-row digits 1-9, 0
        if (key is >= VirtualKey.Number1 and <= VirtualKey.Number9)
        {
            return (ushort)(0x001E + (key - VirtualKey.Number1));
        }
        if (key == VirtualKey.Number0)
        {
            return 0x0027;
        }

        // Function keys F1-F12
        if (key is >= VirtualKey.F1 and <= VirtualKey.F12)
        {
            return (ushort)(0x003A + (key - VirtualKey.F1));
        }
        if (key is >= VirtualKey.F13 and <= VirtualKey.F24)
        {
            return (ushort)(0x0068 + (key - VirtualKey.F13));
        }

        // Numpad digits
        if (key is >= VirtualKey.NumberPad1 and <= VirtualKey.NumberPad9)
        {
            return (ushort)(0x0059 + (key - VirtualKey.NumberPad1));
        }
        if (key == VirtualKey.NumberPad0)
        {
            return 0x0062;
        }

        return key switch
        {
            VirtualKey.Enter => isExtended ? (ushort)0x0058 : (ushort)0x0028,
            VirtualKey.Escape => 0x0029,
            VirtualKey.Back => 0x002A,
            VirtualKey.Tab => 0x002B,
            VirtualKey.Space => 0x002C,
            VirtualKey.CapitalLock => 0x0039,
            VirtualKey.Snapshot => 0x0046,
            VirtualKey.Scroll => 0x0047,
            VirtualKey.Pause => 0x0048,
            VirtualKey.Insert => 0x0049,
            VirtualKey.Home => 0x004A,
            VirtualKey.PageUp => 0x004B,
            VirtualKey.Delete => 0x004C,
            VirtualKey.End => 0x004D,
            VirtualKey.PageDown => 0x004E,
            VirtualKey.Right => 0x004F,
            VirtualKey.Left => 0x0050,
            VirtualKey.Down => 0x0051,
            VirtualKey.Up => 0x0052,
            VirtualKey.NumberKeyLock => 0x0053,
            VirtualKey.Divide => 0x0054,
            VirtualKey.Multiply => 0x0055,
            VirtualKey.Subtract => 0x0056,
            VirtualKey.Add => 0x0057,
            VirtualKey.Decimal => 0x0063,
            VirtualKey.Application => 0x0065,

            // Modifiers (distinguish Left vs Right when Windows sends generic Shift/Control/Menu)
            VirtualKey.LeftShift => 0x00E1,
            VirtualKey.RightShift => 0x00E5,
            VirtualKey.Shift => scanCode == 0x36 ? (ushort)0x00E5 : (ushort)0x00E1,
            VirtualKey.LeftControl => 0x00E0,
            VirtualKey.RightControl => 0x00E4,
            VirtualKey.Control => isExtended ? (ushort)0x00E4 : (ushort)0x00E0,
            VirtualKey.LeftMenu => 0x00E2,
            VirtualKey.RightMenu => 0x00E6,
            VirtualKey.Menu => isExtended ? (ushort)0x00E6 : (ushort)0x00E2,
            VirtualKey.LeftWindows => 0x00E3,
            VirtualKey.RightWindows => 0x00E7,

            // OEM punctuation keys (US layout)
            (VirtualKey)189 => 0x002D, // -
            (VirtualKey)187 => 0x002E, // =
            (VirtualKey)219 => 0x002F, // [
            (VirtualKey)221 => 0x0030, // ]
            (VirtualKey)220 => 0x0031, // \
            (VirtualKey)186 => 0x0033, // ;
            (VirtualKey)222 => 0x0034, // '
            (VirtualKey)192 => 0x0035, // `
            (VirtualKey)188 => 0x0036, // ,
            (VirtualKey)190 => 0x0037, // .
            (VirtualKey)191 => 0x0038, // /
            _ => null
        };
    }

    private static ushort? MapScanCodeSet1ToQmk(uint scanCode, bool isExtended)
    {
        if (isExtended)
        {
            return scanCode switch
            {
                0x1C => 0x0058, // KP Enter
                0x1D => 0x00E4, // RCtrl
                0x35 => 0x0054, // KP /
                0x38 => 0x00E6, // RAlt
                0x47 => 0x004A, // Home
                0x48 => 0x0052, // Up
                0x49 => 0x004B, // PageUp
                0x4B => 0x0050, // Left
                0x4D => 0x004F, // Right
                0x4F => 0x004D, // End
                0x50 => 0x0051, // Down
                0x51 => 0x004E, // PageDown
                0x52 => 0x0049, // Insert
                0x53 => 0x004C, // Delete
                0x5B => 0x00E3, // LGui
                0x5C => 0x00E7, // RGui
                0x5D => 0x0065, // Application
                _ => null
            };
        }

        return scanCode switch
        {
            0x01 => 0x0029, // Esc
            0x02 => 0x001E, // 1
            0x03 => 0x001F, // 2
            0x04 => 0x0020, // 3
            0x05 => 0x0021, // 4
            0x06 => 0x0022, // 5
            0x07 => 0x0023, // 6
            0x08 => 0x0024, // 7
            0x09 => 0x0025, // 8
            0x0A => 0x0026, // 9
            0x0B => 0x0027, // 0
            0x0C => 0x002D, // -
            0x0D => 0x002E, // =
            0x0E => 0x002A, // Backspace
            0x0F => 0x002B, // Tab
            0x10 => 0x0014, // Q
            0x11 => 0x001A, // W
            0x12 => 0x0008, // E
            0x13 => 0x0015, // R
            0x14 => 0x0017, // T
            0x15 => 0x001C, // Y
            0x16 => 0x0018, // U
            0x17 => 0x000C, // I
            0x18 => 0x0012, // O
            0x19 => 0x0013, // P
            0x1A => 0x002F, // [
            0x1B => 0x0030, // ]
            0x1C => 0x0028, // Enter
            0x1D => 0x00E0, // LCtrl
            0x1E => 0x0004, // A
            0x1F => 0x0016, // S
            0x20 => 0x0007, // D
            0x21 => 0x0009, // F
            0x22 => 0x000A, // G
            0x23 => 0x000B, // H
            0x24 => 0x000D, // J
            0x25 => 0x000E, // K
            0x26 => 0x000F, // L
            0x27 => 0x0033, // ;
            0x28 => 0x0034, // '
            0x29 => 0x0035, // `
            0x2A => 0x00E1, // LShift
            0x2B => 0x0031, // \
            0x2C => 0x001D, // Z
            0x2D => 0x001B, // X
            0x2E => 0x0006, // C
            0x2F => 0x0019, // V
            0x30 => 0x0005, // B
            0x31 => 0x0011, // N
            0x32 => 0x0010, // M
            0x33 => 0x0036, // ,
            0x34 => 0x0037, // .
            0x35 => 0x0038, // /
            0x36 => 0x00E5, // RShift
            0x37 => 0x0055, // KP *
            0x38 => 0x00E2, // LAlt
            0x39 => 0x002C, // Space
            0x3A => 0x0039, // CapsLock
            0x3B => 0x003A, // F1
            0x3C => 0x003B, // F2
            0x3D => 0x003C, // F3
            0x3E => 0x003D, // F4
            0x3F => 0x003E, // F5
            0x40 => 0x003F, // F6
            0x41 => 0x0040, // F7
            0x42 => 0x0041, // F8
            0x43 => 0x0042, // F9
            0x44 => 0x0043, // F10
            0x45 => 0x0053, // NumLock
            0x46 => 0x0047, // ScrollLock
            0x47 => 0x005F, // KP 7
            0x48 => 0x0060, // KP 8
            0x49 => 0x0061, // KP 9
            0x4A => 0x0056, // KP -
            0x4B => 0x005C, // KP 4
            0x4C => 0x005D, // KP 5
            0x4D => 0x005E, // KP 6
            0x4E => 0x0057, // KP +
            0x4F => 0x0059, // KP 1
            0x50 => 0x005A, // KP 2
            0x51 => 0x005B, // KP 3
            0x52 => 0x0062, // KP 0
            0x53 => 0x0063, // KP .
            0x56 => 0x0064, // ISO Non-US \
            0x57 => 0x0044, // F11
            0x58 => 0x0045, // F12
            _ => null
        };
    }

    private sealed class KeyPickerOption(KeycodeEntryDto entry, bool useMac)
    {
        public KeycodeEntryDto Entry { get; } = entry;
        public override string ToString() => $"{Entry.GetDisplayLabel(useMac)}   ({Entry.QmkId})";
    }
}
