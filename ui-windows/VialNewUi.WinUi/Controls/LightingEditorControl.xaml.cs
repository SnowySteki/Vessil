using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Native;
using Windows.UI;

namespace VialNewUi.WinUi.Controls;

/// <summary>
/// Step 4C Lighting tab supporting QMK Backlight, QMK RGBLight, and VialRGB.
/// </summary>
public sealed partial class LightingEditorControl : UserControl
{
    private ulong? _sessionId;
    private SemaphoreSlim? _sessionLock;
    private LightingStateDto? _lighting;
    private bool _isReadOnly;
    private bool _suppressEvents;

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
        _sessionId = sessionId;
        _sessionLock = sessionLock;
        _lighting = snapshot.Lighting;
        _isReadOnly = isReadOnly;

        RefreshUi();
    }

    public void SetReadOnly(bool isReadOnly)
    {
        _isReadOnly = isReadOnly;
        UpdateEnabledState();
    }

    public void ClearSession()
    {
        _sessionId = null;
        _lighting = null;
        UnsupportedCard.Visibility = Visibility.Visible;
        EditorGrid.Visibility = Visibility.Collapsed;
        UpdateEnabledState();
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
        bool editable = _sessionId.HasValue && HasAnyLighting && !_isReadOnly;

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

    private async Task ApplyUpdateAsync(object payload, string label)
    {
        if (_suppressEvents || !_sessionId.HasValue || _sessionLock is null || _isReadOnly)
        {
            return;
        }
        ulong sid = _sessionId.Value;
        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                LightingStateDto updated = await Task.Run(() => VialCoreClient.SetLighting(sid, payload));
                if (_sessionId == sid)
                {
                    _lighting = updated;
                }
            }
            finally
            {
                _sessionLock.Release();
            }
            StatusMessage?.Invoke(this, $"Updated {label}.");
        }
        catch (Exception ex)
        {
            StatusMessage?.Invoke(this, $"Could not update {label}: {ex.Message}");
        }
    }

    private async void VialRgbEffectCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || VialRgbEffectCombo.SelectedItem is not LightingEffectInfoDto ef)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "vial_rgb_mode", mode = ef.Id }, $"VialRGB effect ({ef.Name})");
    }

    private async void VialRgbBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        VialRgbBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.VialRgb is null)
        {
            return;
        }
        _lighting.VialRgb.Val = val;
        await ApplyUpdateAsync(
            new { type = "vial_rgb_color", hue = _lighting.VialRgb.Hue, sat = _lighting.VialRgb.Sat, val },
            "VialRGB brightness");
    }

    private async void VialRgbSpeedSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        VialRgbSpeedValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.VialRgb is null)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "vial_rgb_speed", value = val }, "VialRGB speed");
    }

    private async void VialRgbColorButton_Click(object sender, RoutedEventArgs e)
    {
        if (_lighting?.VialRgb is not { } vrgb)
        {
            return;
        }
        Color? picked = await ShowColorDialogAsync("Pick VialRGB Color", Hsv255ToColor(vrgb.Hue, vrgb.Sat, 255));
        if (!picked.HasValue)
        {
            return;
        }
        (byte h, byte s, _) = ColorToHsv255(picked.Value);
        VialRgbColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(h, s, 255));
        await ApplyUpdateAsync(new { type = "vial_rgb_color", hue = h, sat = s, val = vrgb.Val }, "VialRGB color");
    }

    private async void RgblightEffectCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || RgblightEffectCombo.SelectedItem is not LightingEffectInfoDto ef)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "rgblight_effect", effect = (byte)ef.Id }, $"RGBLight effect ({ef.Name})");
    }

    private async void RgblightBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        RgblightBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Rgblight is null)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "rgblight_brightness", value = val }, "RGBLight brightness");
    }

    private async void RgblightSpeedSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        RgblightSpeedValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Rgblight is null)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "rgblight_speed", value = val }, "RGBLight speed");
    }

    private async void RgblightColorButton_Click(object sender, RoutedEventArgs e)
    {
        if (_lighting?.Rgblight is not { } rgb)
        {
            return;
        }
        Color? picked = await ShowColorDialogAsync("Pick RGBLight Color", Hsv255ToColor(rgb.Hue, rgb.Sat, 255));
        if (!picked.HasValue)
        {
            return;
        }
        (byte h, byte s, _) = ColorToHsv255(picked.Value);
        RgblightColorSwatch.Background = new SolidColorBrush(Hsv255ToColor(h, s, 255));
        await ApplyUpdateAsync(new { type = "rgblight_color", hue = h, sat = s, val = rgb.Brightness }, "RGBLight color");
    }

    private async void BacklightBrightnessSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        byte val = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
        BacklightBrightnessValue.Text = val.ToString();
        if (_suppressEvents || _lighting?.Backlight is null)
        {
            return;
        }
        await ApplyUpdateAsync(new { type = "backlight_brightness", value = val }, "backlight brightness");
    }

    private async void BacklightBreathingToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _lighting?.Backlight is null)
        {
            return;
        }
        await ApplyUpdateAsync(
            new { type = "backlight_breathing", enabled = BacklightBreathingToggle.IsOn },
            "backlight breathing");
    }

    private async void SaveButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _sessionLock is null || _isReadOnly)
        {
            return;
        }
        ulong sid = _sessionId.Value;
        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                await Task.Run(() => VialCoreClient.SaveLighting(sid));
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
        var picker = new ColorPicker
        {
            Color = initial,
            IsAlphaEnabled = false,
            IsColorSliderVisible = true,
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
