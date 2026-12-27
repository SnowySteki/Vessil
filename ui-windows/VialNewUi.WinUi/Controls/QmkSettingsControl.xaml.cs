using Microsoft.UI;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Native;

namespace VialNewUi.WinUi.Controls;

/// <summary>
/// Step 4D QMK Settings editor driven by the bundled schema returned by vial_core.dll.
/// </summary>
public sealed partial class QmkSettingsControl : UserControl
{
    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private KeyboardSnapshotDto? _snapshot;
    private List<QmkSettingsTabDto> _allTabs = [];
    private List<QmkSettingsTabDto> _visibleTabs = [];
    private Dictionary<ushort, uint> _savedValues = [];
    private Dictionary<ushort, uint> _draftValues = [];
    private readonly List<TextBlock> _categoryLabels = [];
    private int _selectedTabIndex;
    private bool _isReadOnly;
    private bool _isBusy;

    public event EventHandler<string>? StatusMessage;

    public QmkSettingsControl()
    {
        InitializeComponent();
    }

    public void SetSession(
        ulong sessionId,
        KeyboardSnapshotDto snapshot,
        SemaphoreSlim sessionLock,
        bool isReadOnly)
    {
        _sessionId = sessionId;
        _sessionLock = sessionLock;
        _snapshot = snapshot;
        _isReadOnly = isReadOnly;
        _selectedTabIndex = 0;

        if (_allTabs.Count == 0)
        {
            try
            {
                _allTabs = VialCoreClient.GetQmkSettingsSchema();
            }
            catch (Exception ex)
            {
                StatusMessage?.Invoke(this, $"Could not load QMK Settings schema: {ex.Message}");
            }
        }

        ReloadFromSnapshot(snapshot);
    }

    public void UpdateFromSnapshot(KeyboardSnapshotDto snapshot)
    {
        _snapshot = snapshot;
        ReloadFromSnapshot(snapshot);
    }

    public void SetReadOnly(bool isReadOnly)
    {
        _isReadOnly = isReadOnly;
        UpdateButtonStates();
    }

    public void ClearSession()
    {
        _sessionId = null;
        _snapshot = null;
        _visibleTabs.Clear();
        _savedValues.Clear();
        _draftValues.Clear();
        CategoryListPanel.Children.Clear();
        FieldsPanel.Children.Clear();
        EditorGrid.Visibility = Visibility.Collapsed;
        UnsupportedCard.Visibility = Visibility.Visible;
        UpdateButtonStates();
    }

    private void ReloadFromSnapshot(KeyboardSnapshotDto snapshot)
    {
        _savedValues.Clear();
        _draftValues.Clear();
        foreach (KeyValuePair<string, uint> kv in snapshot.QmkSettings)
        {
            if (ushort.TryParse(kv.Key, out ushort qsid))
            {
                _savedValues[qsid] = kv.Value;
                _draftValues[qsid] = kv.Value;
            }
        }

        HashSet<ushort> supportedSet = snapshot.SupportedQmkSettings.ToHashSet();
        _visibleTabs = _allTabs
            .Select(tab => new QmkSettingsTabDto
            {
                Name = tab.Name,
                Fields = tab.Fields.Where(f => supportedSet.Contains(f.Qsid) && _savedValues.ContainsKey(f.Qsid)).ToList()
            })
            .Where(t => t.Fields.Count > 0)
            .ToList();

        bool supported = _visibleTabs.Count > 0;
        UnsupportedCard.Visibility = supported ? Visibility.Collapsed : Visibility.Visible;
        EditorGrid.Visibility = supported ? Visibility.Visible : Visibility.Collapsed;
        if (!supported)
        {
            UnsupportedText.Text = snapshot.IsSideloaded
                ? "VIA sideloaded keyboards do not expose QMK Settings."
                : $"{snapshot.Name} does not report any supported QMK Settings.";
            UpdateButtonStates();
            return;
        }

        _selectedTabIndex = Math.Clamp(_selectedTabIndex, 0, _visibleTabs.Count - 1);
        RebuildCategoryList();
        RebuildFields();
        UpdateButtonStates();
    }

    private void RebuildCategoryList()
    {
        CategoryListPanel.Children.Clear();
        _categoryLabels.Clear();
        for (int i = 0; i < _visibleTabs.Count; i++)
        {
            int idx = i;
            QmkSettingsTabDto tab = _visibleTabs[i];
            bool tabDirty = tab.Fields.Any(f => _draftValues.GetValueOrDefault(f.Qsid) != _savedValues.GetValueOrDefault(f.Qsid));

            var label = new TextBlock
            {
                Text = tabDirty ? $"{tab.Name} *" : tab.Name,
                FontSize = 14,
                FontWeight = FontWeights.SemiBold
            };
            _categoryLabels.Add(label);

            var btn = new ToggleButton
            {
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
                Padding = new Thickness(12, 8, 12, 8),
                CornerRadius = new CornerRadius(6),
                IsChecked = i == _selectedTabIndex,
                Content = label
            };
            btn.Click += (_, _) =>
            {
                _selectedTabIndex = idx;
                UpdateCategorySelections();
                RebuildFields();
            };
            CategoryListPanel.Children.Add(btn);
        }
    }

    private void UpdateCategorySelections()
    {
        for (int i = 0; i < CategoryListPanel.Children.Count; i++)
        {
            if (CategoryListPanel.Children[i] is ToggleButton tb)
            {
                tb.IsChecked = i == _selectedTabIndex;
            }
        }
    }

    private void UpdateCategoryDirtyMarkers()
    {
        for (int i = 0; i < _visibleTabs.Count && i < _categoryLabels.Count; i++)
        {
            QmkSettingsTabDto tab = _visibleTabs[i];
            bool tabDirty = tab.Fields.Any(f => _draftValues.GetValueOrDefault(f.Qsid) != _savedValues.GetValueOrDefault(f.Qsid));
            string desired = tabDirty ? $"{tab.Name} *" : tab.Name;
            if (_categoryLabels[i].Text != desired)
            {
                _categoryLabels[i].Text = desired;
            }
        }
    }

    private void RebuildFields()
    {
        FieldsPanel.Children.Clear();
        if (_selectedTabIndex < 0 || _selectedTabIndex >= _visibleTabs.Count)
        {
            return;
        }

        QmkSettingsTabDto tab = _visibleTabs[_selectedTabIndex];
        CategoryTitle.Text = tab.Name;

        foreach (QmkSettingsFieldDto field in tab.Fields)
        {
            if (field.FieldType == "boolean")
            {
                uint current = _draftValues.GetValueOrDefault(field.Qsid);
                uint mask = 1u << field.Bit;
                var sw = new ToggleSwitch
                {
                    Header = field.Title,
                    IsOn = (current & mask) != 0,
                    OnContent = "On",
                    OffContent = "Off"
                };
                sw.Toggled += (_, _) =>
                {
                    uint val = _draftValues.GetValueOrDefault(field.Qsid);
                    _draftValues[field.Qsid] = sw.IsOn ? (val | mask) : (val & ~mask);
                    UpdateCategoryDirtyMarkers();
                    UpdateButtonStates();
                };
                FieldsPanel.Children.Add(sw);
            }
            else if (field.FieldType == "integer")
            {
                uint current = _draftValues.GetValueOrDefault(field.Qsid);
                long min = field.Min ?? 0;
                long max = field.Max ?? 65535;
                var grid = new Grid { ColumnSpacing = 12 };
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

                var lbl = new TextBlock
                {
                    Text = field.Title,
                    FontSize = 12,
                    TextWrapping = TextWrapping.Wrap,
                    VerticalAlignment = VerticalAlignment.Center
                };
                var num = new NumberBox
                {
                    Minimum = min,
                    Maximum = max,
                    SmallChange = 1,
                    LargeChange = 10,
                    SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline,
                    Value = current,
                    Width = 160
                };
                num.ValueChanged += (_, args) =>
                {
                    if (double.IsNaN(args.NewValue))
                    {
                        return;
                    }
                    uint clamped = (uint)Math.Clamp(Math.Round(args.NewValue), min, max);
                    if (_draftValues.GetValueOrDefault(field.Qsid) != clamped)
                    {
                        _draftValues[field.Qsid] = clamped;
                        UpdateCategoryDirtyMarkers();
                        UpdateButtonStates();
                    }
                };
                Grid.SetColumn(lbl, 0);
                Grid.SetColumn(num, 1);
                grid.Children.Add(lbl);
                grid.Children.Add(num);
                FieldsPanel.Children.Add(grid);
            }
        }
    }

    private bool HasDirtyChanges =>
        _draftValues.Any(kv => _savedValues.GetValueOrDefault(kv.Key) != kv.Value);

    private void RevertButton_Click(object sender, RoutedEventArgs e)
    {
        _draftValues = new Dictionary<ushort, uint>(_savedValues);
        RebuildCategoryList();
        RebuildFields();
        UpdateButtonStates();
    }

    private async void SaveButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _isReadOnly || _isBusy || !HasDirtyChanges)
        {
            return;
        }

        List<KeyValuePair<ushort, uint>> changed = _draftValues
            .Where(kv => _savedValues.GetValueOrDefault(kv.Key) != kv.Value)
            .ToList();

        ulong expectedSid = _sessionId.Value;
        _isBusy = true;
        UpdateButtonStates();

        int savedCount = 0;
        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                foreach (KeyValuePair<ushort, uint> kv in changed)
                {
                    if (_isReadOnly || _sessionId != expectedSid)
                    {
                        break;
                    }
                    ushort qsid = kv.Key;
                    uint val = kv.Value;
                    await Task.Run(() => VialCoreClient.SetQmkSetting(expectedSid, qsid, val));
                    savedCount++;
                    if (_sessionId == expectedSid)
                    {
                        _savedValues[qsid] = val;
                        if (_snapshot is not null)
                        {
                            _snapshot.QmkSettings[qsid.ToString()] = val;
                        }
                    }
                }
            }
            finally
            {
                _sessionLock.Release();
            }

            if (savedCount > 0)
            {
                StatusMessage?.Invoke(this, $"Saved {savedCount} QMK {(savedCount == 1 ? "setting" : "settings")}.");
            }
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not save QMK Settings: {ex.Message}");
        }
        finally
        {
            _isBusy = false;
            UpdateCategoryDirtyMarkers();
            UpdateButtonStates();
        }
    }

    private async void ResetButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _isReadOnly || _isBusy)
        {
            return;
        }

        ulong expectedSid = _sessionId.Value;
        try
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
                    Title = "Reset QMK Settings?",
                    Content = "Reset all QMK Settings on this keyboard back to firmware defaults?",
                    PrimaryButtonText = "Reset",
                    CloseButtonText = "Cancel",
                    DefaultButton = ContentDialogButton.Close,
                    RequestedTheme = ActualTheme,
                    XamlRoot = XamlRoot
                };
                confirmResult = await confirm.ShowAsync();
            }

            if (confirmResult != ContentDialogResult.Primary || _isReadOnly || _sessionId != expectedSid)
            {
                return;
            }

            _isBusy = true;
            UpdateButtonStates();

            Dictionary<string, uint>? reloaded = null;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isReadOnly || _sessionId != expectedSid)
                {
                    return;
                }
                reloaded = await Task.Run(() => VialCoreClient.ResetQmkSettings(expectedSid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (reloaded is not null && _sessionId == expectedSid && _snapshot is not null)
            {
                _snapshot.QmkSettings = reloaded;
                ReloadFromSnapshot(_snapshot);
                StatusMessage?.Invoke(this, "Reset QMK Settings to firmware defaults.");
            }
        }
        catch (Exception ex)
        {
            AppLog.LogError("QmkSettingsReset", ex);
            StatusMessage?.Invoke(this, $"Could not reset QMK Settings: {ex.Message}");
        }
        finally
        {
            _isBusy = false;
            UpdateButtonStates();
        }
    }

    private void UpdateButtonStates()
    {
        bool supported = _sessionId.HasValue && _visibleTabs.Count > 0;
        bool dirty = HasDirtyChanges;

        RevertButton.IsEnabled = supported && dirty && !_isBusy;
        ResetButton.IsEnabled = supported && !_isReadOnly && !_isBusy;
        SaveButton.IsEnabled = supported && !_isReadOnly && dirty && !_isBusy;

        ToolTipService.SetToolTip(
            ResetTooltipWrapper,
            _isReadOnly
                ? "Turn off Read-Only Safety to reset QMK Settings."
                : "Reset all QMK Settings to firmware defaults.");
        ToolTipService.SetToolTip(
            SaveTooltipWrapper,
            _isReadOnly
                ? "Turn off Read-Only Safety to save QMK Settings."
                : (!dirty ? "No unsaved setting changes." : "Write changed QMK Settings to keyboard."));
    }
}
