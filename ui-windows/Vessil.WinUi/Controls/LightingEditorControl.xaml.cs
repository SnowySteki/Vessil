using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Vessil.WinUi.Native;
using Windows.System;
using Windows.UI;

namespace Vessil.WinUi.Controls;

/// <summary>
/// Lighting tab featuring a frameless live keyboard glow preview above a unified
/// sidebar card with clickable effects, sliders, quick color presets, hex entry,
/// and an inline Hue/Saturation color spectrum.
/// Slider and color drags are coalesced into a single-flight sender (~40 ms spacing)
/// so dragging updates hardware smoothly without piling up USB HID writes.
/// </summary>
public sealed partial class LightingEditorControl : UserControl
{
    private enum LightingZone
    {
        VialRgb,
        Rgblight,
        Backlight
    }

    private sealed record PresetColor(string Name, Color Color);

    private static readonly PresetColor[] PresetColors =
    [
        new("Red", Color.FromArgb(255, 0xFF, 0x3B, 0x30)),
        new("Orange", Color.FromArgb(255, 0xFF, 0x95, 0x00)),
        new("Yellow", Color.FromArgb(255, 0xFF, 0xCC, 0x00)),
        new("Green", Color.FromArgb(255, 0x34, 0xC7, 0x59)),
        new("Mint", Color.FromArgb(255, 0x00, 0xC7, 0xBE)),
        new("Cyan", Color.FromArgb(255, 0x32, 0xAD, 0xE6)),
        new("Blue", Color.FromArgb(255, 0x00, 0x7A, 0xFF)),
        new("Indigo", Color.FromArgb(255, 0x58, 0x56, 0xD6)),
        new("Purple", Color.FromArgb(255, 0xAF, 0x52, 0xDE)),
        new("White", Color.FromArgb(255, 0xFF, 0xFF, 0xFF))
    ];

    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private KeyboardSnapshotDto? _snapshot;
    private LightingStateDto? _lighting;
    private Dictionary<int, int> _selectedOptions = [];
    private readonly List<LightingZone> _availableZones = [];
    private readonly List<Button> _presetButtons = [];
    private LightingZone _activeZone;
    private bool _isReadOnly;
    private bool _suppressEvents;
    private byte _lastAppliedHue;
    private byte _lastAppliedSat;

    private readonly Dictionary<string, (LightingUpdateDto Update, string Label)> _pendingUpdates = [];
    private readonly object _pendingSync = new();
    private bool _isDrainingUpdates;

    public event EventHandler<string>? StatusMessage;

    public LightingEditorControl()
    {
        InitializeComponent();
        PreviewCanvas.SetLightingPreviewMode(true);
        BuildPresetSwatches();
    }

    private void BuildPresetSwatches()
    {
        PresetSwatchesPanel.Children.Clear();
        _presetButtons.Clear();

        foreach (PresetColor preset in PresetColors)
        {
            var swatch = new Border
            {
                HorizontalAlignment = HorizontalAlignment.Stretch,
                VerticalAlignment = VerticalAlignment.Stretch,
                CornerRadius = new CornerRadius(4),
                Background = new SolidColorBrush(preset.Color)
            };

            var button = new Button
            {
                Width = 24,
                Height = 24,
                MinWidth = 0,
                MinHeight = 0,
                Padding = new Thickness(2),
                CornerRadius = new CornerRadius(6),
                HorizontalContentAlignment = HorizontalAlignment.Stretch,
                VerticalContentAlignment = VerticalAlignment.Stretch,
                Content = swatch,
                Tag = preset.Color
            };
            ToolTipService.SetToolTip(button, $"{preset.Name} ({FormatHex(preset.Color)})");
            button.Click += PresetColorButton_Click;

            _presetButtons.Add(button);
            PresetSwatchesPanel.Children.Add(button);
        }
    }

    public void SetSession(
        ulong sessionId,
        KeyboardSnapshotDto snapshot,
        Dictionary<int, int> selectedLayoutOptions,
        SemaphoreSlim sessionLock,
        bool isReadOnly,
        bool useMacLabels)
    {
        ClearPendingUpdates();
        _sessionId = sessionId;
        _sessionLock = sessionLock;
        _snapshot = snapshot;
        _lighting = snapshot.Lighting;
        _selectedOptions = new Dictionary<int, int>(selectedLayoutOptions);
        _isReadOnly = isReadOnly;

        PreviewCanvas.UseMacLabels = useMacLabels;
        PreviewCanvas.SetKeyboard(snapshot, 0, _selectedOptions);

        RebuildAvailableZones();
        _activeZone = _availableZones.Count > 0 ? _availableZones[0] : LightingZone.VialRgb;
        RefreshUi();
    }

    public void UpdateSnapshot(KeyboardSnapshotDto snapshot, Dictionary<int, int>? selectedLayoutOptions = null)
    {
        _snapshot = snapshot;
        if (selectedLayoutOptions is not null)
        {
            _selectedOptions = new Dictionary<int, int>(selectedLayoutOptions);
            PreviewCanvas.SetKeyboard(snapshot, 0, _selectedOptions);
        }
        else
        {
            PreviewCanvas.UpdateSnapshot(snapshot, preserveSelection: false);
        }
        UpdateKeyboardPreview();
    }

    public void SetLayoutOptions(Dictionary<int, int> selectedOptions)
    {
        _selectedOptions = new Dictionary<int, int>(selectedOptions);
        PreviewCanvas.SetLayoutOptions(_selectedOptions);
        UpdateKeyboardPreview();
    }

    public void SetUseMacLabels(bool useMac)
    {
        PreviewCanvas.UseMacLabels = useMac;
    }

    public void SetReadOnly(bool isReadOnly)
    {
        _isReadOnly = isReadOnly;
        if (isReadOnly)
        {
            ClearPendingUpdates();
        }
        UpdateEnabledState();
    }

    public void ClearSession()
    {
        ClearPendingUpdates();
        _sessionId = null;
        _snapshot = null;
        _lighting = null;
        _availableZones.Clear();
        _selectedOptions.Clear();
        EffectsListPanel.Children.Clear();
        ZoneSwitcherGrid.Children.Clear();
        ZoneSwitcherGrid.ColumnDefinitions.Clear();
        PreviewCanvas.SetKeyboard(null, 0, []);
        UnsupportedCard.Visibility = Visibility.Visible;
        EditorGrid.Visibility = Visibility.Collapsed;
        UpdateEnabledState();
    }

    private void ClearPendingUpdates()
    {
        lock (_pendingSync)
        {
            _pendingUpdates.Clear();
        }
    }

    private void RebuildAvailableZones()
    {
        _availableZones.Clear();
        if (_lighting?.VialRgb is not null)
        {
            _availableZones.Add(LightingZone.VialRgb);
        }
        if (_lighting?.Rgblight is not null)
        {
            _availableZones.Add(LightingZone.Rgblight);
        }
        if (_lighting?.Backlight is not null)
        {
            _availableZones.Add(LightingZone.Backlight);
        }
    }

    private bool HasAnyLighting => _availableZones.Count > 0;

    private static string ZoneShortLabel(LightingZone zone) => zone switch
    {
        LightingZone.VialRgb => "Per-Key",
        LightingZone.Rgblight => "Underglow",
        LightingZone.Backlight => "Backlight",
        _ => "Lighting"
    };

    private static string ZoneFullTitle(LightingZone zone) => zone switch
    {
        LightingZone.VialRgb => "VialRGB (Per-Key RGB)",
        LightingZone.Rgblight => "QMK RGBLight (Underglow)",
        LightingZone.Backlight => "QMK Backlight",
        _ => "Lighting"
    };

    private void RefreshUi()
    {
        bool supported = HasAnyLighting;
        UnsupportedCard.Visibility = supported ? Visibility.Collapsed : Visibility.Visible;
        EditorGrid.Visibility = supported ? Visibility.Visible : Visibility.Collapsed;
        if (!supported || _lighting is null)
        {
            if (_snapshot is not null)
            {
                UnsupportedText.Text = _snapshot.IsSideloaded
                    ? "VIA sideloaded keyboards do not declare lighting controls here."
                    : $"{_snapshot.Name} does not declare Backlight, RGBLight, or VialRGB in its definition.";
            }
            UpdateEnabledState();
            return;
        }

        if (!_availableZones.Contains(_activeZone))
        {
            _activeZone = _availableZones[0];
        }

        RebuildZoneSwitcher();
        RefreshActiveZoneUi();
    }

    private void RebuildZoneSwitcher()
    {
        ZoneSwitcherGrid.Children.Clear();
        ZoneSwitcherGrid.ColumnDefinitions.Clear();

        bool showSwitcher = _availableZones.Count > 1;
        ZoneSwitcherBorder.Visibility = showSwitcher ? Visibility.Visible : Visibility.Collapsed;
        if (!showSwitcher)
        {
            return;
        }

        for (int i = 0; i < _availableZones.Count; i++)
        {
            LightingZone zone = _availableZones[i];
            ZoneSwitcherGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            var btn = new RadioButton
            {
                Content = ZoneShortLabel(zone),
                GroupName = "LightingZones",
                Style = ThemeStyles.Get("SegmentedItemStyle"),
                IsChecked = zone == _activeZone
            };
            btn.Click += (_, _) =>
            {
                if (_activeZone != zone)
                {
                    _activeZone = zone;
                    RefreshActiveZoneUi();
                }
            };
            Grid.SetColumn(btn, i);
            ZoneSwitcherGrid.Children.Add(btn);
        }
    }

    private void RefreshActiveZoneUi()
    {
        if (_lighting is null)
        {
            return;
        }

        _suppressEvents = true;

        bool hideSidebar = _availableZones.Count == 1 && _activeZone == LightingZone.Backlight;
        EffectsSidebarBorder.Visibility = hideSidebar ? Visibility.Collapsed : Visibility.Visible;
        EffectsSidebarColumn.Width = hideSidebar ? new GridLength(0) : new GridLength(220);

        UpdateActiveZoneHeaderTitle();

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            EffectsSidebarHeader.Visibility = Visibility.Visible;
            EffectsListScroll.Visibility = Visibility.Visible;
            BacklightSidebarNote.Visibility = Visibility.Collapsed;
            SpeedRow.Visibility = Visibility.Visible;
            BreathingRow.Visibility = Visibility.Collapsed;
            ColorPresetsSection.Visibility = Visibility.Visible;
            ColorSpectrumFrame.Visibility = Visibility.Visible;

            RebuildEffectsList(vrgb.SupportedEffects, vrgb.Mode);
            int maxBri = Math.Max(1, (int)vrgb.MaximumBrightness);
            BrightnessSlider.Maximum = maxBri;
            BrightnessSlider.Value = Math.Clamp((int)vrgb.Val, 0, maxBri);
            UpdatePercentLabel(BrightnessValueText, vrgb.Val, maxBri);

            SpeedSlider.Maximum = 255;
            SpeedSlider.Value = vrgb.Speed;
            UpdatePercentLabel(SpeedValueText, vrgb.Speed, 255);

            _lastAppliedHue = vrgb.Hue;
            _lastAppliedSat = vrgb.Sat;
            SyncColorIndicators(vrgb.Hue, vrgb.Sat, syncSpectrum: true);
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            EffectsSidebarHeader.Visibility = Visibility.Visible;
            EffectsListScroll.Visibility = Visibility.Visible;
            BacklightSidebarNote.Visibility = Visibility.Collapsed;
            SpeedRow.Visibility = Visibility.Visible;
            BreathingRow.Visibility = Visibility.Collapsed;
            ColorPresetsSection.Visibility = Visibility.Visible;
            ColorSpectrumFrame.Visibility = Visibility.Visible;

            RebuildEffectsList(rgb.Effects, rgb.Effect);
            BrightnessSlider.Maximum = 255;
            BrightnessSlider.Value = rgb.Brightness;
            UpdatePercentLabel(BrightnessValueText, rgb.Brightness, 255);

            SpeedSlider.Maximum = 255;
            SpeedSlider.Value = rgb.Speed;
            UpdatePercentLabel(SpeedValueText, rgb.Speed, 255);

            _lastAppliedHue = rgb.Hue;
            _lastAppliedSat = rgb.Sat;
            SyncColorIndicators(rgb.Hue, rgb.Sat, syncSpectrum: true);
        }
        else if (_activeZone == LightingZone.Backlight && _lighting.Backlight is { } bl)
        {
            EffectsSidebarHeader.Visibility = Visibility.Collapsed;
            EffectsListScroll.Visibility = Visibility.Collapsed;
            BacklightSidebarNote.Visibility = hideSidebar ? Visibility.Collapsed : Visibility.Visible;
            SpeedRow.Visibility = Visibility.Collapsed;
            BreathingRow.Visibility = Visibility.Visible;
            ColorPresetsSection.Visibility = Visibility.Collapsed;
            ColorSpectrumFrame.Visibility = Visibility.Collapsed;

            BrightnessSlider.Maximum = 255;
            BrightnessSlider.Value = bl.Brightness;
            UpdatePercentLabel(BrightnessValueText, bl.Brightness, 255);
            BacklightBreathingToggle.IsOn = bl.Breathing;
        }

        _suppressEvents = false;
        UpdateEnabledState();
        UpdateKeyboardPreview();
    }

    private void RebuildEffectsList(IReadOnlyList<LightingEffectInfoDto> effects, ushort selectedEffectId)
    {
        EffectsListPanel.Children.Clear();
        foreach (LightingEffectInfoDto ef in effects)
        {
            LightingEffectInfoDto captured = ef;
            var btn = new RadioButton
            {
                Content = ef.Name,
                GroupName = "LightingEffects",
                Style = ThemeStyles.Get("CategoryTabStyle"),
                IsChecked = ef.Id == selectedEffectId
            };
            btn.Click += (_, _) => OnEffectSelected(captured);
            EffectsListPanel.Children.Add(btn);
        }
    }

    private void OnEffectSelected(LightingEffectInfoDto effect)
    {
        if (_suppressEvents || _lighting is null)
        {
            return;
        }

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            vrgb.Mode = effect.Id;
            UpdateActiveZoneHeaderTitle();
            UpdateEnabledState();
            UpdateKeyboardPreview();
            EnqueueUpdate("vialrgb_mode", LightingUpdateDto.VialRgbMode(effect.Id), $"VialRGB effect ({effect.Name})");
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            rgb.Effect = (byte)Math.Clamp((int)effect.Id, 0, 255);
            UpdateActiveZoneHeaderTitle();
            UpdateEnabledState();
            UpdateKeyboardPreview();
            EnqueueUpdate("rgblight_effect", LightingUpdateDto.RgblightEffect(rgb.Effect), $"RGBLight effect ({effect.Name})");
        }
    }

    private LightingEffectInfoDto? GetActiveEffect()
    {
        if (_activeZone == LightingZone.VialRgb && _lighting?.VialRgb is { } vrgb)
        {
            return vrgb.SupportedEffects.FirstOrDefault(e => e.Id == vrgb.Mode);
        }
        if (_activeZone == LightingZone.Rgblight && _lighting?.Rgblight is { } rgb)
        {
            return rgb.Effects.FirstOrDefault(e => e.Id == rgb.Effect);
        }
        return null;
    }

    private bool ActiveEffectUsesColor()
    {
        if (_activeZone == LightingZone.Backlight)
        {
            return false;
        }
        LightingEffectInfoDto? effect = GetActiveEffect();
        return effect is null || effect.UsesColor;
    }

    private void UpdateActiveZoneHeaderTitle()
    {
        string baseTitle = ZoneFullTitle(_activeZone);
        LightingEffectInfoDto? effect = GetActiveEffect();
        ActiveZoneTitle.Text = effect is not null ? $"{baseTitle} · {effect.Name}" : baseTitle;
    }

    private void UpdateEnabledState()
    {
        bool hasSession = _sessionId.HasValue && HasAnyLighting;
        bool editable = hasSession && !_isReadOnly;
        bool usesColor = ActiveEffectUsesColor();
        bool colorEditable = editable && usesColor;

        ReadOnlyNotice.Visibility = hasSession && _isReadOnly ? Visibility.Visible : Visibility.Collapsed;

        // Disable effect selection while Read-Only is ON so local state matches hardware.
        EffectsListPanel.IsHitTestVisible = editable;
        EffectsListPanel.Opacity = editable ? 1.0 : 0.6;

        BrightnessSlider.IsEnabled = editable;
        SpeedSlider.IsEnabled = editable;
        BacklightBreathingToggle.IsEnabled = editable;

        ColorNotUsedBadge.Visibility = _activeZone != LightingZone.Backlight && !usesColor
            ? Visibility.Visible
            : Visibility.Collapsed;
        ColorPresetsSection.Opacity = usesColor ? 1.0 : 0.5;
        ColorSpectrumFrame.Opacity = usesColor ? 1.0 : 0.35;
        ColorSpectrumFrame.IsHitTestVisible = colorEditable;
        InlineColorSpectrum.IsEnabled = colorEditable;
        HexColorBox.IsEnabled = colorEditable;
        foreach (Button presetBtn in _presetButtons)
        {
            presetBtn.IsEnabled = colorEditable;
        }

        SaveButton.IsEnabled = editable;
        ToolTipService.SetToolTip(
            SaveTooltipWrapper,
            !_isReadOnly
                ? "Save current lighting settings to keyboard EEPROM."
                : "Turn off Read-Only Safety to change or save lighting settings.");
    }

    private void UpdateKeyboardPreview()
    {
        if (_lighting is null)
        {
            PreviewCanvas.UpdateLightingPreview(null);
            PreviewCaptionText.Text = string.Empty;
            return;
        }

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            double maxBri = Math.Max(1.0, vrgb.MaximumBrightness);
            LightingEffectInfoDto? effect = GetActiveEffect();
            if (vrgb.Mode == 0 || vrgb.Val == 0)
            {
                PreviewCanvas.UpdateLightingPreview(new LightingPreviewState(LightingPreviewKind.Off, Color.FromArgb(255, 0, 0, 0), 0));
                PreviewCaptionText.Text = "Lighting off";
                return;
            }
            bool usesColor = effect is null || effect.UsesColor;
            double brightness = Math.Clamp(vrgb.Val / maxBri, 0.0, 1.0);
            PreviewCanvas.UpdateLightingPreview(usesColor
                ? new LightingPreviewState(LightingPreviewKind.SolidColor, Hsv255ToColor(vrgb.Hue, vrgb.Sat, 255), brightness)
                : new LightingPreviewState(LightingPreviewKind.Rainbow, Color.FromArgb(255, 255, 255, 255), brightness));
            string name = effect?.Name ?? $"Effect {vrgb.Mode}";
            PreviewCaptionText.Text = $"{name} — color & brightness preview (animations run on hardware)";
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            LightingEffectInfoDto? effect = GetActiveEffect();
            if (rgb.Effect == 0 || rgb.Brightness == 0)
            {
                PreviewCanvas.UpdateLightingPreview(new LightingPreviewState(LightingPreviewKind.Off, Color.FromArgb(255, 0, 0, 0), 0));
                PreviewCaptionText.Text = "Underglow off";
                return;
            }
            bool usesColor = effect is null || effect.UsesColor;
            double brightness = Math.Clamp(rgb.Brightness / 255.0, 0.0, 1.0);
            PreviewCanvas.UpdateLightingPreview(usesColor
                ? new LightingPreviewState(LightingPreviewKind.SolidColor, Hsv255ToColor(rgb.Hue, rgb.Sat, 255), brightness)
                : new LightingPreviewState(LightingPreviewKind.Rainbow, Color.FromArgb(255, 255, 255, 255), brightness));
            string name = effect?.Name ?? $"Effect {rgb.Effect}";
            PreviewCaptionText.Text = $"{name} — color & brightness preview (animations run on hardware)";
        }
        else if (_activeZone == LightingZone.Backlight && _lighting.Backlight is { } bl)
        {
            if (bl.Brightness == 0)
            {
                PreviewCanvas.UpdateLightingPreview(new LightingPreviewState(LightingPreviewKind.Off, Color.FromArgb(255, 0, 0, 0), 0));
                PreviewCaptionText.Text = "Backlight off";
                return;
            }
            PreviewCanvas.UpdateLightingPreview(new LightingPreviewState(
                LightingPreviewKind.BacklightWhite,
                Color.FromArgb(255, 224, 240, 255),
                Math.Clamp(bl.Brightness / 255.0, 0.0, 1.0)));
            PreviewCaptionText.Text = bl.Breathing
                ? "Single-color backlight — Breathing enabled (runs on hardware)"
                : "Single-color backlight brightness preview";
        }
    }

    private void SyncColorIndicators(byte hue, byte sat, bool syncSpectrum)
    {
        Color preview = Hsv255ToColor(hue, sat, 255);
        CurrentColorSwatch.Background = new SolidColorBrush(preview);
        if (HexColorBox.FocusState == FocusState.Unfocused)
        {
            HexColorBox.Text = FormatHex(preview);
        }
        if (syncSpectrum)
        {
            bool prev = _suppressEvents;
            _suppressEvents = true;
            InlineColorSpectrum.Color = preview;
            _suppressEvents = prev;
        }
    }

    private void ApplyPickedHueSat(byte hue, byte sat, bool syncSpectrum)
    {
        if (_lighting is null)
        {
            return;
        }

        _lastAppliedHue = hue;
        _lastAppliedSat = sat;

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            vrgb.Hue = hue;
            vrgb.Sat = sat;
            SyncColorIndicators(hue, sat, syncSpectrum);
            UpdateKeyboardPreview();
            EnqueueUpdate("vialrgb_color", LightingUpdateDto.VialRgbColor(hue, sat, vrgb.Val), "VialRGB color");
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            rgb.Hue = hue;
            rgb.Sat = sat;
            SyncColorIndicators(hue, sat, syncSpectrum);
            UpdateKeyboardPreview();
            EnqueueUpdate("rgblight_color", LightingUpdateDto.RgblightColor(hue, sat, rgb.Brightness), "RGBLight color");
        }
    }

    /// <summary>
    /// Stores only the latest pending update per channel key and drains them one at a time.
    /// </summary>
    private void EnqueueUpdate(string channelKey, LightingUpdateDto payload, string label)
    {
        if (_suppressEvents || !_sessionId.HasValue || _sessionLock is null || _isReadOnly)
        {
            return;
        }

        ulong expectedSid = _sessionId.Value;
        bool startWorker;
        lock (_pendingSync)
        {
            _pendingUpdates[channelKey] = (payload, label);
            startWorker = !_isDrainingUpdates;
            if (startWorker)
            {
                _isDrainingUpdates = true;
            }
        }

        if (startWorker)
        {
            _ = DrainPendingUpdatesAsync(expectedSid);
        }
    }

    private async Task DrainPendingUpdatesAsync(ulong expectedSid)
    {
        try
        {
            while (true)
            {
                // Brief pacing window coalesces rapid slider/spectrum drags into one packet.
                await Task.Delay(40);

                KeyValuePair<string, (LightingUpdateDto Update, string Label)> next;
                lock (_pendingSync)
                {
                    if (_pendingUpdates.Count == 0 || _isReadOnly || _sessionId != expectedSid)
                    {
                        _pendingUpdates.Clear();
                        _isDrainingUpdates = false;
                        return;
                    }
                    next = _pendingUpdates.First();
                    _pendingUpdates.Remove(next.Key);
                }

                if (_sessionLock is not { } sessionLock)
                {
                    continue;
                }

                try
                {
                    await sessionLock.WaitAsync();
                    try
                    {
                        if (_isReadOnly || _sessionId != expectedSid)
                        {
                            ClearPendingUpdates();
                            return;
                        }
                        LightingStateDto updated = await Task.Run(() => VialCoreClient.SetLighting(expectedSid, next.Value.Update));
                        if (_sessionId == expectedSid)
                        {
                            _lighting = updated;
                        }
                    }
                    finally
                    {
                        sessionLock.Release();
                    }
                    StatusMessage?.Invoke(this, $"Updated {next.Value.Label}.");
                }
                catch (Exception ex)
                {
                    StatusMessage?.Invoke(this, $"Could not update {next.Value.Label}: {ex.Message}");
                }
            }
        }
        catch (Exception ex)
        {
            AppLog.LogError("LightingDrain", ex);
        }
        finally
        {
            lock (_pendingSync)
            {
                _isDrainingUpdates = false;
            }
        }
    }

    private void BrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        int max = (int)Math.Max(1, Math.Round(BrightnessSlider.Maximum));
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, max);
        UpdatePercentLabel(BrightnessValueText, val, max);

        if (_suppressEvents || _lighting is null)
        {
            return;
        }

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            vrgb.Val = val;
            UpdateKeyboardPreview();
            EnqueueUpdate(
                "vialrgb_color",
                LightingUpdateDto.VialRgbColor(vrgb.Hue, vrgb.Sat, val),
                "VialRGB brightness");
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            rgb.Brightness = val;
            UpdateKeyboardPreview();
            EnqueueUpdate(
                "rgblight_brightness",
                LightingUpdateDto.RgblightBrightness(val),
                "RGBLight brightness");
        }
        else if (_activeZone == LightingZone.Backlight && _lighting.Backlight is { } bl)
        {
            bl.Brightness = val;
            UpdateKeyboardPreview();
            EnqueueUpdate(
                "backlight_brightness",
                LightingUpdateDto.BacklightBrightness(val),
                "backlight brightness");
        }
    }

    private void SpeedSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        UpdatePercentLabel(SpeedValueText, val, 255);

        if (_suppressEvents || _lighting is null)
        {
            return;
        }

        if (_activeZone == LightingZone.VialRgb && _lighting.VialRgb is { } vrgb)
        {
            vrgb.Speed = val;
            EnqueueUpdate("vialrgb_speed", LightingUpdateDto.VialRgbSpeed(val), "VialRGB speed");
        }
        else if (_activeZone == LightingZone.Rgblight && _lighting.Rgblight is { } rgb)
        {
            rgb.Speed = val;
            EnqueueUpdate("rgblight_speed", LightingUpdateDto.RgblightSpeed(val), "RGBLight speed");
        }
    }

    private void BacklightBreathingToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _lighting?.Backlight is null)
        {
            return;
        }
        _lighting.Backlight.Breathing = BacklightBreathingToggle.IsOn;
        UpdateKeyboardPreview();
        EnqueueUpdate(
            "backlight_breathing",
            LightingUpdateDto.BacklightBreathing(BacklightBreathingToggle.IsOn),
            "backlight breathing");
    }

    private void InlineColorSpectrum_ColorChanged(ColorSpectrum sender, ColorChangedEventArgs args)
    {
        if (_suppressEvents || _isReadOnly || !_sessionId.HasValue || !ActiveEffectUsesColor())
        {
            return;
        }

        (byte h, byte s, _) = ColorToHsv255(args.NewColor);
        if (h == _lastAppliedHue && s == _lastAppliedSat)
        {
            return;
        }

        ApplyPickedHueSat(h, s, syncSpectrum: false);
    }

    private void PresetColorButton_Click(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _isReadOnly || !_sessionId.HasValue || !ActiveEffectUsesColor())
        {
            return;
        }

        if (sender is Button { Tag: Color color })
        {
            (byte h, byte s, _) = ColorToHsv255(color);
            ApplyPickedHueSat(h, s, syncSpectrum: true);
        }
    }

    private void HexColorBox_KeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            CommitHexInput();
            e.Handled = true;
        }
    }

    private void HexColorBox_LostFocus(object sender, RoutedEventArgs e)
    {
        CommitHexInput();
    }

    private void CommitHexInput()
    {
        if (_suppressEvents || _lighting is null)
        {
            return;
        }

        if (TryParseHexColor(HexColorBox.Text, out Color color) && !_isReadOnly && _sessionId.HasValue && ActiveEffectUsesColor())
        {
            (byte h, byte s, _) = ColorToHsv255(color);
            ApplyPickedHueSat(h, s, syncSpectrum: true);
            HexColorBox.Text = FormatHex(Hsv255ToColor(h, s, 255));
        }
        else
        {
            HexColorBox.Text = FormatHex(Hsv255ToColor(_lastAppliedHue, _lastAppliedSat, 255));
        }
    }

    private async void SaveButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _isReadOnly)
        {
            return;
        }
        ulong expectedSid = _sessionId.Value;
        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                if (_isReadOnly || _sessionId != expectedSid)
                {
                    return;
                }
                await Task.Run(() => VialCoreClient.SaveLighting(expectedSid));
            }
            finally
            {
                _sessionLock.Release();
            }
            StatusMessage?.Invoke(this, "Saved lighting settings to keyboard EEPROM.");
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not save lighting settings: {ex.Message}");
        }
    }

    private static void UpdatePercentLabel(TextBlock target, int value, int max)
    {
        int pct = (int)Math.Clamp(Math.Round(value * 100.0 / Math.Max(1, max)), 0, 100);
        target.Text = $"{pct}%";
        ToolTipService.SetToolTip(target, $"{value} / {max}");
    }

    private static string FormatHex(Color c) => $"#{c.R:X2}{c.G:X2}{c.B:X2}";

    private static bool TryParseHexColor(string? raw, out Color color)
    {
        color = default;
        if (string.IsNullOrWhiteSpace(raw))
        {
            return false;
        }
        string cleaned = raw.Trim().TrimStart('#');
        if (cleaned.Length != 6)
        {
            return false;
        }
        if (!uint.TryParse(cleaned, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out uint rgb))
        {
            return false;
        }
        color = Color.FromArgb(
            255,
            (byte)((rgb >> 16) & 0xFF),
            (byte)((rgb >> 8) & 0xFF),
            (byte)(rgb & 0xFF));
        return true;
    }

    private static Color Hsv255ToColor(byte h, byte s, byte v)
    {
        double hd = h / 255.0 * 360.0;
        double sd = s / 255.0;
        double vd = v / 255.0;
        double c = vd * sd;
        double x = c * (1.0 - Math.Abs((hd / 60.0) % 2.0 - 1.0));
        double m = vd - c;
        (double r, double g, double b) = hd switch
        {
            < 60 => (c, x, 0.0),
            < 120 => (x, c, 0.0),
            < 180 => (0.0, c, x),
            < 240 => (0.0, x, c),
            < 300 => (x, 0.0, c),
            _ => (c, 0.0, x)
        };
        return Color.FromArgb(
            255,
            (byte)Math.Clamp(Math.Round((r + m) * 255.0), 0, 255),
            (byte)Math.Clamp(Math.Round((g + m) * 255.0), 0, 255),
            (byte)Math.Clamp(Math.Round((b + m) * 255.0), 0, 255));
    }

    private static (byte H, byte S, byte V) ColorToHsv255(Color c)
    {
        double r = c.R / 255.0;
        double g = c.G / 255.0;
        double b = c.B / 255.0;
        double max = Math.Max(r, Math.Max(g, b));
        double min = Math.Min(r, Math.Min(g, b));
        double d = max - min;
        double h = 0.0;
        if (d > 0.0001)
        {
            if (Math.Abs(max - r) < 0.0001)
            {
                h = 60.0 * (((g - b) / d) % 6.0);
            }
            else if (Math.Abs(max - g) < 0.0001)
            {
                h = 60.0 * (((b - r) / d) + 2.0);
            }
            else
            {
                h = 60.0 * (((r - g) / d) + 4.0);
            }
            if (h < 0.0)
            {
                h += 360.0;
            }
        }
        double s = max <= 0.0001 ? 0.0 : d / max;
        return (
            (byte)Math.Clamp(Math.Round(h / 360.0 * 255.0), 0, 255),
            (byte)Math.Clamp(Math.Round(s * 255.0), 0, 255),
            (byte)Math.Clamp(Math.Round(max * 255.0), 0, 255));
    }
}
