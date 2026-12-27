using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Native;
using Windows.UI;

namespace VialNewUi.WinUi.Controls;

/// <summary>
/// Step 4C Lighting tab supporting QMK Backlight, QMK RGBLight, and VialRGB.
/// Slider drags are coalesced into a single-flight sender (~40 ms spacing) so dragging
/// smoothly updates hardware without piling up hundreds of USB HID writes.
/// </summary>
public sealed partial class LightingEditorControl : UserControl
{
    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private LightingStateDto? _lighting;
    private bool _isReadOnly;
    private bool _suppressEvents;

    private readonly Dictionary<string, (LightingUpdateDto Update, string Label)> _pendingUpdates = [];
    private readonly object _pendingSync = new();
    private bool _isDrainingUpdates;

    public event EventHandler<string>? StatusMessage;

    public LightingEditorControl()
    {
        InitializeComponent();
    }

    public void SetSession(
        ulong sessionId,
        KeyboardSnapshotDto snapshot,
        SemaphoreSlim sessionLock,
        bool isReadOnly)
    {
        ClearPendingUpdates();
        _sessionId = sessionId;
        _sessionLock = sessionLock;
        _lighting = snapshot.Lighting;
        _isReadOnly = isReadOnly;

        RefreshUi();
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
        _lighting = null;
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

    private bool HasAnyLighting =>
        _lighting?.VialRgb is not null || _lighting?.Rgblight is not null || _lighting?.Backlight is not null;

    private void RefreshUi()
    {
        bool supported = HasAnyLighting;
        UnsupportedCard.Visibility = supported ? Visibility.Collapsed : Visibility.Visible;
        EditorGrid.Visibility = supported ? Visibility.Visible : Visibility.Collapsed;
        if (!supported || _lighting is null)
        {
            UpdateEnabledState();
            return;
        }

        _suppressEvents = true;

        if (_lighting.VialRgb is { } vrgb)
        {
            VialRgbCard.Visibility = Visibility.Visible;
            VialRgbEffectCombo.Items.Clear();
            int sel = 0;
            for (int i = 0; i < vrgb.SupportedEffects.Count; i++)
            {
                VialRgbEffectCombo.Items.Add(vrgb.SupportedEffects[i]);
                if (vrgb.SupportedEffects[i].Id == vrgb.Mode)
                {
                    sel = i;
                }
            }
            if (VialRgbEffectCombo.Items.Count > 0)
            {
                VialRgbEffectCombo.SelectedIndex = sel;
            }
            VialRgbBrightnessSlider.Maximum = Math.Max(1, (int)vrgb.MaximumBrightness);
            VialRgbBrightnessSlider.Value = vrgb.Val;
            VialRgbBrightnessValue.Text = vrgb.Val.ToString();
            VialRgbSpeedSlider.Value = vrgb.Speed;
            VialRgbSpeedValue.Text = vrgb.Speed.ToString();
            VialRgbColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(vrgb.Hue, vrgb.Sat, 255));
        }
        else
        {
            VialRgbCard.Visibility = Visibility.Collapsed;
        }

        if (_lighting.Rgblight is { } rgb)
        {
            RgblightCard.Visibility = Visibility.Visible;
            RgblightEffectCombo.Items.Clear();
            int sel = 0;
            for (int i = 0; i < rgb.Effects.Count; i++)
            {
                RgblightEffectCombo.Items.Add(rgb.Effects[i]);
                if (rgb.Effects[i].Id == rgb.Effect)
                {
                    sel = i;
                }
            }
            if (RgblightEffectCombo.Items.Count > 0)
            {
                RgblightEffectCombo.SelectedIndex = sel;
            }
            RgblightBrightnessSlider.Value = rgb.Brightness;
            RgblightBrightnessValue.Text = rgb.Brightness.ToString();
            RgblightSpeedSlider.Value = rgb.Speed;
            RgblightSpeedValue.Text = rgb.Speed.ToString();
            RgblightColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(rgb.Hue, rgb.Sat, 255));
        }
        else
        {
            RgblightCard.Visibility = Visibility.Collapsed;
        }

        if (_lighting.Backlight is { } bl)
        {
            BacklightCard.Visibility = Visibility.Visible;
            BacklightBrightnessSlider.Value = bl.Brightness;
            BacklightBrightnessValue.Text = bl.Brightness.ToString();
            BacklightBreathingToggle.IsOn = bl.Breathing;
        }
        else
        {
            BacklightCard.Visibility = Visibility.Collapsed;
        }

        _suppressEvents = false;
        UpdateEnabledState();
    }

    private void UpdateEnabledState()
    {
        bool hasSession = _sessionId.HasValue && HasAnyLighting;
        bool editable = hasSession && !_isReadOnly;

        ReadOnlyNotice.Visibility = hasSession && _isReadOnly ? Visibility.Visible : Visibility.Collapsed;

        VialRgbEffectCombo.IsEnabled = editable;
        VialRgbBrightnessSlider.IsEnabled = editable;
        VialRgbSpeedSlider.IsEnabled = editable;
        VialRgbColorButton.IsEnabled = editable;

        RgblightEffectCombo.IsEnabled = editable;
        RgblightBrightnessSlider.IsEnabled = editable;
        RgblightSpeedSlider.IsEnabled = editable;
        RgblightColorButton.IsEnabled = editable;

        BacklightBrightnessSlider.IsEnabled = editable;
        BacklightBreathingToggle.IsEnabled = editable;

        SaveButton.IsEnabled = editable;
        ToolTipService.SetToolTip(
            SaveTooltipWrapper,
            !_isReadOnly
                ? "Save current lighting settings to keyboard EEPROM."
                : "Turn off Read-Only Safety to change or save lighting settings.");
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
                // Brief pacing window coalesces rapid slider drags into one packet.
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

    private void VialRgbEffectCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || VialRgbEffectCombo.SelectedItem is not LightingEffectInfoDto ef)
        {
            return;
        }
        EnqueueUpdate("vialrgb_mode", LightingUpdateDto.VialRgbMode(ef.Id), $"VialRGB effect ({ef.Name})");
    }

    private void VialRgbBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        VialRgbBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.VialRgb is null)
        {
            return;
        }
        _lighting.VialRgb.Val = val;
        EnqueueUpdate(
            "vialrgb_color",
            LightingUpdateDto.VialRgbColor(_lighting.VialRgb.Hue, _lighting.VialRgb.Sat, val),
            "VialRGB brightness");
    }

    private void VialRgbSpeedSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        VialRgbSpeedValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.VialRgb is null)
        {
            return;
        }
        EnqueueUpdate("vialrgb_speed", LightingUpdateDto.VialRgbSpeed(val), "VialRGB speed");
    }

    private async void VialRgbColorButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            if (_isReadOnly || !_sessionId.HasValue || _lighting?.VialRgb is not { } vrgb)
            {
                return;
            }
            ulong expectedSid = _sessionId.Value;
            Color? picked = await ShowColorDialogAsync("Pick VialRGB Color", Hsv255ToColor(vrgb.Hue, vrgb.Sat, 255));
            if (!picked.HasValue || _isReadOnly || _sessionId != expectedSid || _lighting?.VialRgb is not { } current)
            {
                return;
            }
            (byte h, byte s, _) = ColorToHsv255(picked.Value);
            VialRgbColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(h, s, 255));
            EnqueueUpdate("vialrgb_color", LightingUpdateDto.VialRgbColor(h, s, current.Val), "VialRGB color");
        }
        catch (Exception ex)
        {
            AppLog.LogError("VialRgbColorPicker", ex);
            StatusMessage?.Invoke(this, $"Could not open color picker: {ex.Message}");
        }
    }

    private void RgblightEffectCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || RgblightEffectCombo.SelectedItem is not LightingEffectInfoDto ef)
        {
            return;
        }
        EnqueueUpdate("rgblight_effect", LightingUpdateDto.RgblightEffect((byte)ef.Id), $"RGBLight effect ({ef.Name})");
    }

    private void RgblightBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        RgblightBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Rgblight is null)
        {
            return;
        }
        EnqueueUpdate("rgblight_brightness", LightingUpdateDto.RgblightBrightness(val), "RGBLight brightness");
    }

    private void RgblightSpeedSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        RgblightSpeedValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Rgblight is null)
        {
            return;
        }
        EnqueueUpdate("rgblight_speed", LightingUpdateDto.RgblightSpeed(val), "RGBLight speed");
    }

    private async void RgblightColorButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            if (_isReadOnly || !_sessionId.HasValue || _lighting?.Rgblight is not { } rgb)
            {
                return;
            }
            ulong expectedSid = _sessionId.Value;
            Color? picked = await ShowColorDialogAsync("Pick RGBLight Color", Hsv255ToColor(rgb.Hue, rgb.Sat, 255));
            if (!picked.HasValue || _isReadOnly || _sessionId != expectedSid || _lighting?.Rgblight is not { } current)
            {
                return;
            }
            (byte h, byte s, _) = ColorToHsv255(picked.Value);
            RgblightColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(h, s, 255));
            EnqueueUpdate("rgblight_color", LightingUpdateDto.RgblightColor(h, s, current.Brightness), "RGBLight color");
        }
        catch (Exception ex)
        {
            AppLog.LogError("RgblightColorPicker", ex);
            StatusMessage?.Invoke(this, $"Could not open color picker: {ex.Message}");
        }
    }

    private void BacklightBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        BacklightBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Backlight is null)
        {
            return;
        }
        EnqueueUpdate("backlight_brightness", LightingUpdateDto.BacklightBrightness(val), "backlight brightness");
    }

    private void BacklightBreathingToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _lighting?.Backlight is null)
        {
            return;
        }
        EnqueueUpdate(
            "backlight_breathing",
            LightingUpdateDto.BacklightBreathing(BacklightBreathingToggle.IsOn),
            "backlight breathing");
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

    private async Task<Color?> ShowColorDialogAsync(string title, Color initial)
    {
        using IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog();
        if (dialogScope is null)
        {
            return null;
        }

        // Disable the brightness slider in the color picker because brightness is controlled
        // separately by the main slider (otherwise dark picked shades snap back to V=255).
        var picker = new ColorPicker
        {
            Color = initial,
            IsAlphaEnabled = false,
            IsColorSliderVisible = false,
            IsHexInputVisible = true
        };
        var dialog = new ContentDialog
        {
            Title = title,
            Content = picker,
            PrimaryButtonText = "Apply",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
            RequestedTheme = ActualTheme,
            XamlRoot = XamlRoot
        };
        return await dialog.ShowAsync() == ContentDialogResult.Primary ? picker.Color : null;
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
