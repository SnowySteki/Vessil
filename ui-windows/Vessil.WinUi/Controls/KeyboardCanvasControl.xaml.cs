using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Vessil.WinUi.Native;
using Windows.UI;

namespace Vessil.WinUi.Controls;

/// <summary>
/// Event payload emitted when the user clicks a keycap or rotary encoder on the canvas.
/// </summary>
public sealed class SelectedKeyInfo : EventArgs
{
    public required KeyGeometryDto Geometry { get; init; }
    public required string Kind { get; init; }
    public required string SlotLabel { get; init; }
    public required KeycodeLabelDto Keycode { get; init; }
}

public enum LightingPreviewKind
{
    Off,
    SolidColor,
    Rainbow,
    BacklightWhite
}

public sealed record LightingPreviewState(
    LightingPreviewKind Kind,
    Color Color,
    double Brightness);

/// <summary>
/// Draws a Vial keyboard layout (standard keys, wide/stepped keys, rotated split clusters,
/// and rotary encoders) on a vector canvas that scales cleanly to any monitor DPI.
/// </summary>
public sealed partial class KeyboardCanvasControl : UserControl
{
    // All pixel sizes and gaps stay even numbers for crisp alignment and clean design tokens.
    private const double UnitPx = 64.0;
    private const double KeyGapPx = 4.0;
    private const double CanvasPaddingPx = 8.0;
    private const double KeyCornerRadiusPx = 8.0;

    private KeyboardSnapshotDto? _snapshot;
    private int _activeLayer;
    private Dictionary<int, int> _selectedOptions = [];
    private Border? _selectedElement;
    private Border? _hoveredElement;
    private KeyGeometryDto? _selectedGeometry;
    private bool _useMacLabels;
    private bool _matrixMode;
    private bool _lightingPreviewMode;
    private LightingPreviewState? _lightingPreview;
    private double _layoutMinX;
    private double _layoutSpanX = 1.0;

    private readonly HashSet<(byte Row, byte Col)> _highlightedKeys = [];
    private readonly Dictionary<(byte Row, byte Col), List<KeyVisual>> _keyVisuals = [];
    private readonly List<EncoderVisual> _encoderVisuals = [];
    private bool[][]? _pressedMatrix;
    private IReadOnlySet<(byte Row, byte Col)>? _testedKeys;

    // Cached theme styles so 20 Hz Matrix Tester ticks never perform repeated resource dictionary lookups.
    private Style? _styleKeyDefault;
    private Style? _styleKeyHover;
    private Style? _styleKeySelected;
    private Style? _styleKeyHighlight;
    private Style? _styleKeyPressed;
    private Style? _styleKeyTested;
    private Style? _styleEncDefault;
    private Style? _styleEncHover;
    private Style? _styleEncSelected;
    private Style? _styleTextPrimary;
    private Style? _styleTextOnAccent;

    private sealed record KeyVisual(Border Border, TextBlock Text, KeyGeometryDto Geometry, string SlotLabel);
    private sealed record EncoderVisual(Border Border, TextBlock LabelText, KeyGeometryDto Geometry, string SlotLabel);

    public event EventHandler<SelectedKeyInfo>? KeySelected;
    public event EventHandler<(byte Row, byte Col)>? MatrixKeyClicked;

    public bool UseMacLabels
    {
        get => _useMacLabels;
        set
        {
            if (_useMacLabels != value)
            {
                _useMacLabels = value;
                RefreshLabels();
            }
        }
    }

    public KeyboardCanvasControl()
    {
        InitializeComponent();
        CacheStyles();
        ActualThemeChanged += (_, _) =>
        {
            if (_lightingPreviewMode)
            {
                ApplyKeyStates();
            }
        };
    }

    private void CacheStyles()
    {
        _styleKeyDefault = ThemeStyles.Get("KeycapDefaultBorderStyle");
        _styleKeyHover = ThemeStyles.Get("KeycapHoverBorderStyle");
        _styleKeySelected = ThemeStyles.Get("KeycapSelectedBorderStyle");
        _styleKeyHighlight = ThemeStyles.Get("KeycapHighlightBorderStyle");
        _styleKeyPressed = ThemeStyles.Get("KeycapPressedBorderStyle");
        _styleKeyTested = ThemeStyles.Get("KeycapTestedBorderStyle");
        _styleEncDefault = ThemeStyles.Get("EncoderDefaultBorderStyle");
        _styleEncHover = ThemeStyles.Get("EncoderHoverBorderStyle");
        _styleEncSelected = ThemeStyles.Get("EncoderSelectedBorderStyle");
        _styleTextPrimary = ThemeStyles.Get("PrimaryTextStyle");
        _styleTextOnAccent = ThemeStyles.Get("OnAccentTextStyle");
    }

    /// <summary>
    /// Updates the displayed keyboard snapshot, active layer, and selected layout option choices.
    /// </summary>
    public void SetKeyboard(
        KeyboardSnapshotDto? snapshot,
        int activeLayer,
        Dictionary<int, int> selectedOptions)
    {
        _snapshot = snapshot;
        _activeLayer = activeLayer;
        _selectedOptions = new Dictionary<int, int>(selectedOptions);
        _selectedGeometry = null;
        _selectedElement = null;
        RenderKeyboard();
    }

    /// <summary>
    /// Refreshes the canvas from an updated snapshot, optionally keeping the currently selected key.
    /// Updates keycap labels in place when the physical layout has not changed.
    /// </summary>
    public void UpdateSnapshot(KeyboardSnapshotDto snapshot, bool preserveSelection)
    {
        bool sameCount = _snapshot is not null && _snapshot.Keys.Count == snapshot.Keys.Count;
        KeyGeometryDto? previousSelection = preserveSelection ? _selectedGeometry : null;
        _snapshot = snapshot;
        _selectedGeometry = previousSelection;

        if (sameCount && _keyVisuals.Count > 0)
        {
            RefreshLabels();
            return;
        }
        RenderKeyboard();
    }

    /// <summary>
    /// Switches the displayed layer in place without rebuilding visual controls.
    /// </summary>
    public void SetLayer(int activeLayer)
    {
        if (_activeLayer == activeLayer)
        {
            return;
        }
        _activeLayer = activeLayer;
        if (_keyVisuals.Count > 0 || _encoderVisuals.Count > 0)
        {
            RefreshLabels();
            return;
        }
        RenderKeyboard();
    }

    /// <summary>
    /// Applies updated physical layout option choices (for example ANSI vs. ISO or split keys).
    /// </summary>
    public void SetLayoutOptions(Dictionary<int, int> selectedOptions)
    {
        _selectedOptions = new Dictionary<int, int>(selectedOptions);
        RenderKeyboard();
    }

    /// <summary>
    /// Enables or disables Matrix Tester rendering mode.
    /// </summary>
    public void SetMatrixMode(bool enabled)
    {
        if (_matrixMode == enabled)
        {
            return;
        }
        _matrixMode = enabled;
        _selectedGeometry = null;
        _selectedElement = null;
        RenderKeyboard();
    }

    /// <summary>
    /// Enables or disables read-only live lighting glow preview mode.
    /// </summary>
    public void SetLightingPreviewMode(bool enabled)
    {
        if (_lightingPreviewMode == enabled)
        {
            return;
        }
        _lightingPreviewMode = enabled;
        _selectedGeometry = null;
        _selectedElement = null;
        _hoveredElement = null;
        RenderKeyboard();
    }

    /// <summary>
    /// Updates keycap glow tints in place without rebuilding the visual tree.
    /// </summary>
    public void UpdateLightingPreview(LightingPreviewState? preview)
    {
        _lightingPreview = preview;
        ApplyKeyStates();
    }

    /// <summary>
    /// Highlights specific matrix coordinates (used to show physical unlock keys during unlock).
    /// </summary>
    public void SetHighlightedKeys(IReadOnlyCollection<(byte Row, byte Col)>? keys)
    {
        _highlightedKeys.Clear();
        if (keys is not null)
        {
            foreach ((byte Row, byte Col) pair in keys)
            {
                _highlightedKeys.Add(pair);
            }
        }
        ApplyKeyStates();
    }

    /// <summary>
    /// Updates live pressed and previously tested switch states in Matrix Tester mode without cloning sets.
    /// </summary>
    public void UpdateMatrixState(bool[][]? pressed, IReadOnlySet<(byte Row, byte Col)>? tested)
    {
        _pressedMatrix = pressed;
        _testedKeys = tested;
        ApplyKeyStates();
    }

    /// <summary>
    /// Updates all existing keycap and encoder labels/tooltips in place (avoids full visual-tree rebuilds).
    /// </summary>
    public void RefreshLabels()
    {
        if (_matrixMode)
        {
            return;
        }
        foreach (KeyValuePair<(byte Row, byte Col), List<KeyVisual>> kv in _keyVisuals)
        {
            KeycodeLabelDto kc = LookupKeycode(kv.Key.Row, kv.Key.Col);
            string display = FormatDisplayLabel(kc);
            double fontSize = display.Length >= 5 ? 12.0 : 14.0;
            string tip = $"{kc.QmkId} (0x{kc.Code:X4}) — Row {kv.Key.Row}, Col {kv.Key.Col}";
            foreach (KeyVisual vis in kv.Value)
            {
                if (vis.Text.Text != display)
                {
                    vis.Text.Text = display;
                }
                if (Math.Abs(vis.Text.FontSize - fontSize) > 0.1)
                {
                    vis.Text.FontSize = fontSize;
                }
                ToolTipService.SetToolTip(vis.Border, tip);
            }
        }

        foreach (EncoderVisual enc in _encoderVisuals)
        {
            byte encIdx = enc.Geometry.EncoderIndex!.Value;
            byte encDir = enc.Geometry.EncoderDir!.Value;
            KeycodeLabelDto kc = LookupEncoderKeycode(encIdx, encDir);
            string display = FormatDisplayLabel(kc);
            if (string.IsNullOrEmpty(display))
            {
                display = "—";
            }
            if (enc.LabelText.Text != display)
            {
                enc.LabelText.Text = display;
            }
            enc.LabelText.FontSize = display.Length >= 5 ? 10 : 12;
            ToolTipService.SetToolTip(enc.Border, $"{kc.QmkId} (0x{kc.Code:X4}) — {enc.SlotLabel}");
        }
    }

    private void RenderKeyboard()
    {
        KeyCanvas.Children.Clear();
        _keyVisuals.Clear();
        _encoderVisuals.Clear();
        _selectedElement = null;
        _hoveredElement = null;

        if (_snapshot is null || _snapshot.Keys.Count == 0)
        {
            KeyCanvas.Width = 200;
            KeyCanvas.Height = 80;
            return;
        }

        List<KeyGeometryDto> visibleKeys = _snapshot.Keys
            .Where(IsKeyVisible)
            .ToList();

        if (visibleKeys.Count == 0)
        {
            KeyCanvas.Width = 200;
            KeyCanvas.Height = 80;
            return;
        }

        // Compute the exact rotated bounding box across every visible key (handles split thumb clusters).
        double minX = double.PositiveInfinity;
        double minY = double.PositiveInfinity;
        double maxX = double.NegativeInfinity;
        double maxY = double.NegativeInfinity;

        foreach (KeyGeometryDto key in visibleKeys)
        {
            IncludeRectBounds(key, key.X, key.Y, key.Width, key.Height, ref minX, ref minY, ref maxX, ref maxY);
            if (HasSecondaryShape(key))
            {
                IncludeRectBounds(
                    key,
                    key.X + key.X2,
                    key.Y + key.Y2,
                    key.Width2,
                    key.Height2,
                    ref minX,
                    ref minY,
                    ref maxX,
                    ref maxY);
            }
        }

        _layoutMinX = minX;
        _layoutSpanX = Math.Max(0.5, maxX - minX);
        double offsetX = -minX * UnitPx + CanvasPaddingPx;
        double offsetY = -minY * UnitPx + CanvasPaddingPx;
        KeyCanvas.Width = Math.Max(120, (maxX - minX) * UnitPx + CanvasPaddingPx * 2);
        KeyCanvas.Height = Math.Max(80, (maxY - minY) * UnitPx + CanvasPaddingPx * 2);

        foreach (KeyGeometryDto key in visibleKeys)
        {
            if (key.IsDecal)
            {
                continue;
            }

            if (key.EncoderIndex.HasValue && key.EncoderDir.HasValue)
            {
                if (!_matrixMode)
                {
                    AddEncoderElement(key, offsetX, offsetY);
                }
            }
            else if (key.Row.HasValue && key.Col.HasValue)
            {
                AddKeyElement(key, offsetX, offsetY);
            }
        }

        ApplyKeyStates();
    }

    private void ApplyKeyStates()
    {
        if (_lightingPreviewMode)
        {
            ApplyLightingPreviewStates();
            return;
        }

        foreach (KeyValuePair<(byte Row, byte Col), List<KeyVisual>> item in _keyVisuals)
        {
            (byte row, byte col) = item.Key;
            bool highlighted = _highlightedKeys.Contains((row, col));
            bool isPressed = _matrixMode
                && _pressedMatrix is not null
                && row < _pressedMatrix.Length
                && col < _pressedMatrix[row].Length
                && _pressedMatrix[row][col];
            bool isTested = _matrixMode && _testedKeys is not null && _testedKeys.Contains((row, col));

            foreach (KeyVisual vis in item.Value)
            {
                Border border = vis.Border;
                TextBlock text = vis.Text;

                if (highlighted)
                {
                    ApplyBorderStyle(border, _styleKeyHighlight);
                    ApplyTextStyle(text, _styleTextPrimary);
                    continue;
                }

                if (_matrixMode)
                {
                    if (isPressed)
                    {
                        ApplyBorderStyle(border, _styleKeyPressed);
                        ApplyTextStyle(text, _styleTextOnAccent);
                    }
                    else if (isTested)
                    {
                        ApplyBorderStyle(border, _styleKeyTested);
                        ApplyTextStyle(text, _styleTextPrimary);
                    }
                    else
                    {
                        ApplyBorderStyle(border, _hoveredElement == border ? _styleKeyHover : _styleKeyDefault);
                        ApplyTextStyle(text, _styleTextPrimary);
                    }
                    continue;
                }

                if (_selectedElement == border)
                {
                    ApplyBorderStyle(border, _styleKeySelected);
                    ApplyTextStyle(text, _styleTextPrimary);
                }
                else
                {
                    ApplyBorderStyle(border, _hoveredElement == border ? _styleKeyHover : _styleKeyDefault);
                    ApplyTextStyle(text, _styleTextPrimary);
                }
            }
        }
    }

    private bool IsKeyVisible(KeyGeometryDto key)
    {
        if (key.LayoutOption is not { Count: 2 } pair)
        {
            return true;
        }

        int optionIndex = pair[0];
        int choiceIndex = pair[1];
        if (_selectedOptions.TryGetValue(optionIndex, out int selectedChoice))
        {
            return selectedChoice == choiceIndex;
        }
        return choiceIndex == 0;
    }

    private static bool HasSecondaryShape(KeyGeometryDto key)
    {
        return Math.Abs(key.X2) > 0.001
            || Math.Abs(key.Y2) > 0.001
            || Math.Abs(key.Width2 - key.Width) > 0.001
            || Math.Abs(key.Height2 - key.Height) > 0.001;
    }

    private static void IncludeRectBounds(
        KeyGeometryDto key,
        double rectX,
        double rectY,
        double rectW,
        double rectH,
        ref double minX,
        ref double minY,
        ref double maxX,
        ref double maxY)
    {
        double angleRad = key.RotationAngle * Math.PI / 180.0;
        double cos = Math.Cos(angleRad);
        double sin = Math.Sin(angleRad);

        (double px, double py)[] corners =
        [
            (rectX, rectY),
            (rectX + rectW, rectY),
            (rectX + rectW, rectY + rectH),
            (rectX, rectY + rectH)
        ];

        foreach ((double px, double py) in corners)
        {
            double dx = px - key.RotationX;
            double dy = py - key.RotationY;
            double rx = key.RotationX + (dx * cos - dy * sin);
            double ry = key.RotationY + (dx * sin + dy * cos);

            minX = Math.Min(minX, rx);
            minY = Math.Min(minY, ry);
            maxX = Math.Max(maxX, rx);
            maxY = Math.Max(maxY, ry);
        }
    }

    private void AddKeyElement(KeyGeometryDto key, double offsetX, double offsetY)
    {
        byte row = key.Row!.Value;
        byte col = key.Col!.Value;
        KeycodeLabelDto keycode = LookupKeycode(row, col);
        string slotLabel = $"Row {row}, Col {col}";

        double width = Math.Max(24, key.Width * UnitPx - KeyGapPx);
        double height = Math.Max(24, key.Height * UnitPx - KeyGapPx);
        double left = key.X * UnitPx + offsetX + KeyGapPx / 2.0;
        double top = key.Y * UnitPx + offsetY + KeyGapPx / 2.0;

        // If the key is stepped or ISO-shaped, draw its secondary backing cap underneath first.
        if (HasSecondaryShape(key))
        {
            double secW = Math.Max(24, key.Width2 * UnitPx - KeyGapPx);
            double secH = Math.Max(24, key.Height2 * UnitPx - KeyGapPx);
            double secLeft = (key.X + key.X2) * UnitPx + offsetX + KeyGapPx / 2.0;
            double secTop = (key.Y + key.Y2) * UnitPx + offsetY + KeyGapPx / 2.0;

            var secondary = new Border
            {
                Width = secW,
                Height = secH,
                CornerRadius = new CornerRadius(KeyCornerRadiusPx),
                Style = ThemeStyles.Get("KeycapSecondaryCapBorderStyle"),
                IsHitTestVisible = false
            };

            ApplyRotation(secondary, key, key.X + key.X2, key.Y + key.Y2);
            Canvas.SetLeft(secondary, secLeft);
            Canvas.SetTop(secondary, secTop);
            KeyCanvas.Children.Add(secondary);
        }

        string label = _matrixMode
            ? $"{row},{col}"
            : FormatDisplayLabel(keycode);
        double fontSize = _matrixMode ? 12.0 : (label.Length >= 5 ? 12.0 : 14.0);

        var textBlock = new TextBlock
        {
            Text = label,
            FontSize = fontSize,
            FontWeight = FontWeights.SemiBold,
            Style = ThemeStyles.Get("PrimaryTextStyle"),
            TextAlignment = TextAlignment.Center,
            TextWrapping = TextWrapping.Wrap,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(4)
        };

        var border = new Border
        {
            Width = width,
            Height = height,
            CornerRadius = new CornerRadius(KeyCornerRadiusPx),
            Style = ThemeStyles.Get("KeycapDefaultBorderStyle"),
            Child = textBlock
        };

        if (!_keyVisuals.TryGetValue((row, col), out List<KeyVisual>? list))
        {
            list = [];
            _keyVisuals[(row, col)] = list;
        }
        list.Add(new KeyVisual(border, textBlock, key, slotLabel));

        if (_lightingPreviewMode)
        {
            border.IsHitTestVisible = false;
        }
        else if (_matrixMode)
        {
            ToolTipService.SetToolTip(border, $"Matrix {slotLabel}");
            border.PointerPressed += (_, _) => MatrixKeyClicked?.Invoke(this, (row, col));
        }
        else
        {
            ToolTipService.SetToolTip(border, $"{keycode.QmkId} (0x{keycode.Code:X4}) — {slotLabel}");
            WireInteractiveKey(border, key, "Keycap", slotLabel);
            if (_selectedGeometry is not null
                && _selectedGeometry.Row == row
                && _selectedGeometry.Col == col
                && !_selectedGeometry.EncoderIndex.HasValue)
            {
                _selectedGeometry = key;
                _selectedElement = border;
            }
        }

        ApplyRotation(border, key, key.X, key.Y);
        Canvas.SetLeft(border, left);
        Canvas.SetTop(border, top);
        KeyCanvas.Children.Add(border);
    }

    private void AddEncoderElement(KeyGeometryDto key, double offsetX, double offsetY)
    {
        byte encIdx = key.EncoderIndex!.Value;
        byte encDir = key.EncoderDir!.Value;
        KeycodeLabelDto keycode = LookupEncoderKeycode(encIdx, encDir);
        // Verified against vial-qmk (quantum/vial.c): dir 0 = CCW, dir 1 = CW.
        string directionText = encDir == 0 ? "CCW ↺" : "CW ↻";
        string slotLabel = $"Encoder {encIdx} ({(encDir == 0 ? "Counter-Clockwise" : "Clockwise")})";

        double size = Math.Max(40, Math.Min(key.Width, key.Height) * UnitPx - KeyGapPx);
        double left = key.X * UnitPx + offsetX + KeyGapPx / 2.0;
        double top = key.Y * UnitPx + offsetY + KeyGapPx / 2.0;

        var stack = new StackPanel
        {
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Spacing = 2
        };

        stack.Children.Add(new TextBlock
        {
            Text = $"E{encIdx} {directionText}",
            FontSize = 10,
            Style = ThemeStyles.Get("SecondaryTextStyle"),
            HorizontalAlignment = HorizontalAlignment.Center
        });
        string keycodeDisplay = FormatDisplayLabel(keycode);
        if (string.IsNullOrEmpty(keycodeDisplay))
        {
            keycodeDisplay = "—";
        }
        var keycodeText = new TextBlock
        {
            Text = keycodeDisplay,
            FontSize = keycodeDisplay.Length >= 5 ? 10 : 12,
            FontWeight = FontWeights.SemiBold,
            Style = _styleTextPrimary,
            HorizontalAlignment = HorizontalAlignment.Center
        };
        stack.Children.Add(keycodeText);

        var border = new Border
        {
            Width = size,
            Height = size,
            CornerRadius = new CornerRadius(size / 2.0),
            Style = _styleEncDefault,
            Child = stack
        };

        _encoderVisuals.Add(new EncoderVisual(border, keycodeText, key, slotLabel));

        if (_lightingPreviewMode)
        {
            border.IsHitTestVisible = false;
        }
        else
        {
            ToolTipService.SetToolTip(border, $"{keycode.QmkId} (0x{keycode.Code:X4}) — {slotLabel}");
            WireInteractiveKey(border, key, "Rotary Encoder", slotLabel);
        }
        ApplyRotation(border, key, key.X, key.Y);

        Canvas.SetLeft(border, left);
        Canvas.SetTop(border, top);
        KeyCanvas.Children.Add(border);

        if (!_lightingPreviewMode
            && _selectedGeometry is not null
            && _selectedGeometry.EncoderIndex == encIdx
            && _selectedGeometry.EncoderDir == encDir)
        {
            _selectedGeometry = key;
            MarkEncoderSelected(border);
        }
    }

    private void WireInteractiveKey(
        Border border,
        KeyGeometryDto key,
        string kind,
        string slotLabel)
    {
        border.PointerEntered += (_, _) =>
        {
            _hoveredElement = border;
            if (_selectedElement != border && !IsKeyHighlighted(key))
            {
                ApplyBorderStyle(
                    border,
                    kind == "Rotary Encoder" ? _styleEncHover : _styleKeyHover);
            }
        };

        border.PointerExited += (_, _) =>
        {
            if (_hoveredElement == border)
            {
                _hoveredElement = null;
            }
            if (_selectedElement != border)
            {
                if (IsKeyHighlighted(key))
                {
                    ApplyBorderStyle(border, _styleKeyHighlight);
                }
                else
                {
                    ApplyBorderStyle(
                        border,
                        kind == "Rotary Encoder" ? _styleEncDefault : _styleKeyDefault);
                }
            }
        };

        border.PointerPressed += (_, _) =>
        {
            if (_selectedElement is not null && _selectedElement != border)
            {
                bool prevIsEncoder = _selectedGeometry?.EncoderIndex.HasValue == true;
                if (prevIsEncoder)
                {
                    ApplyBorderStyle(_selectedElement, _styleEncDefault);
                }
            }

            _selectedGeometry = key;
            _selectedElement = border;
            if (kind == "Rotary Encoder")
            {
                MarkEncoderSelected(border);
            }
            ApplyKeyStates();

            KeycodeLabelDto currentKeycode = key.EncoderIndex.HasValue && key.EncoderDir.HasValue
                ? LookupEncoderKeycode(key.EncoderIndex.Value, key.EncoderDir.Value)
                : (key.Row.HasValue && key.Col.HasValue
                    ? LookupKeycode(key.Row.Value, key.Col.Value)
                    : new KeycodeLabelDto { Code = 0, QmkId = "KC_NO", Label = string.Empty });

            KeySelected?.Invoke(this, new SelectedKeyInfo
            {
                Geometry = key,
                Kind = kind,
                SlotLabel = slotLabel,
                Keycode = currentKeycode
            });
        };
    }

    private bool IsKeyHighlighted(KeyGeometryDto key) =>
        key.Row.HasValue
        && key.Col.HasValue
        && !key.EncoderIndex.HasValue
        && _highlightedKeys.Contains((key.Row.Value, key.Col.Value));

    private void MarkEncoderSelected(Border border)
    {
        _selectedElement = border;
        ApplyBorderStyle(border, _styleEncSelected);
    }

    private static void ApplyRotation(FrameworkElement element, KeyGeometryDto key, double originX, double originY)
    {
        if (Math.Abs(key.RotationAngle) < 0.001)
        {
            return;
        }

        // KLE specifies the rotation pivot in absolute keyboard units.
        element.RenderTransform = new RotateTransform
        {
            Angle = key.RotationAngle,
            CenterX = (key.RotationX - originX) * UnitPx - KeyGapPx / 2.0,
            CenterY = (key.RotationY - originY) * UnitPx - KeyGapPx / 2.0
        };
    }

    private string FormatDisplayLabel(KeycodeLabelDto keycode) =>
        keycode.GetDisplayLabel(_useMacLabels);

    private KeycodeLabelDto LookupKeycode(byte row, byte col)
    {
        if (_snapshot is not null
            && _activeLayer >= 0
            && _activeLayer < _snapshot.Keymap.Count
            && row < _snapshot.Keymap[_activeLayer].Count
            && col < _snapshot.Keymap[_activeLayer][row].Count)
        {
            return _snapshot.Keymap[_activeLayer][row][col];
        }

        return new KeycodeLabelDto { Code = 0, QmkId = "KC_NO", Label = string.Empty };
    }

    private KeycodeLabelDto LookupEncoderKeycode(byte encIndex, byte encDir)
    {
        if (_snapshot is not null
            && _activeLayer >= 0
            && _activeLayer < _snapshot.Encoders.Count)
        {
            EncoderBindingDto? match = _snapshot.Encoders[_activeLayer]
                .FirstOrDefault(e => e.EncoderIndex == encIndex);
            if (match is not null)
            {
                return encDir == 0 ? match.CounterClockwise : match.Clockwise;
            }
        }

        return new KeycodeLabelDto { Code = 0, QmkId = "KC_NO", Label = string.Empty };
    }

    private void ApplyLightingPreviewStates()
    {
        bool off = _lightingPreview is null
            || _lightingPreview.Kind == LightingPreviewKind.Off
            || _lightingPreview.Brightness <= 0.005;

        if (off)
        {
            foreach (List<KeyVisual> list in _keyVisuals.Values)
            {
                foreach (KeyVisual vis in list)
                {
                    vis.Border.ClearValue(Border.BackgroundProperty);
                    vis.Border.ClearValue(Border.BorderBrushProperty);
                    vis.Border.ClearValue(Border.BorderThicknessProperty);
                    ApplyBorderStyle(vis.Border, _styleKeyDefault);
                    vis.Border.Opacity = 0.65;
                    vis.Text.ClearValue(TextBlock.ForegroundProperty);
                    ApplyTextStyle(vis.Text, _styleTextPrimary);
                }
            }

            foreach (EncoderVisual enc in _encoderVisuals)
            {
                enc.Border.ClearValue(Border.BackgroundProperty);
                enc.Border.ClearValue(Border.BorderBrushProperty);
                enc.Border.ClearValue(Border.BorderThicknessProperty);
                ApplyBorderStyle(enc.Border, _styleEncDefault);
                enc.Border.Opacity = 0.65;
            }
            return;
        }

        bool isLight = ActualTheme == ElementTheme.Light;
        double b = Math.Clamp(_lightingPreview!.Brightness, 0.0, 1.0);
        byte fillAlpha = (byte)Math.Clamp(Math.Round((isLight ? 20.0 : 24.0) + b * (isLight ? 68.0 : 76.0)), 0, 255);
        byte strokeAlpha = (byte)Math.Clamp(Math.Round(80.0 + b * 175.0), 0, 255);

        Color ResolvePreviewColor(KeyGeometryDto geo) => _lightingPreview.Kind switch
        {
            LightingPreviewKind.SolidColor => _lightingPreview.Color,
            LightingPreviewKind.BacklightWhite => isLight
                ? Color.FromArgb(255, 0, 120, 212)
                : Color.FromArgb(255, 224, 240, 255),
            LightingPreviewKind.Rainbow => HsvToColor(
                Math.Clamp((geo.X + geo.Width * 0.5 - _layoutMinX) / _layoutSpanX, 0.0, 1.0) * 360.0,
                0.90,
                1.0),
            _ => _lightingPreview.Color
        };

        foreach (List<KeyVisual> list in _keyVisuals.Values)
        {
            foreach (KeyVisual vis in list)
            {
                Color c = ResolvePreviewColor(vis.Geometry);
                vis.Border.Opacity = 1.0;
                vis.Border.Background = new SolidColorBrush(Color.FromArgb(fillAlpha, c.R, c.G, c.B));
                vis.Border.BorderBrush = new SolidColorBrush(Color.FromArgb(strokeAlpha, c.R, c.G, c.B));
                vis.Border.BorderThickness = new Thickness(2);
                ApplyTextStyle(vis.Text, _styleTextPrimary);
            }
        }

        foreach (EncoderVisual enc in _encoderVisuals)
        {
            Color c = ResolvePreviewColor(enc.Geometry);
            enc.Border.Opacity = 1.0;
            enc.Border.Background = new SolidColorBrush(Color.FromArgb(fillAlpha, c.R, c.G, c.B));
            enc.Border.BorderBrush = new SolidColorBrush(Color.FromArgb(strokeAlpha, c.R, c.G, c.B));
            enc.Border.BorderThickness = new Thickness(2);
        }
    }

    private static Color HsvToColor(double hueDeg, double sat, double val)
    {
        double hd = hueDeg % 360.0;
        if (hd < 0.0)
        {
            hd += 360.0;
        }
        double c = val * sat;
        double x = c * (1.0 - Math.Abs((hd / 60.0) % 2.0 - 1.0));
        double m = val - c;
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

    private static void ApplyBorderStyle(Border border, Style? next)
    {
        if (next is not null && !ReferenceEquals(border.Style, next))
        {
            border.Style = next;
        }
    }

    private static void ApplyTextStyle(TextBlock text, Style? next)
    {
        if (next is not null && !ReferenceEquals(text.Style, next))
        {
            text.Style = next;
        }
    }
}
