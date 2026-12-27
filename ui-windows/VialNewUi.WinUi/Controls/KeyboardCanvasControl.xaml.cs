using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using VialNewUi.WinUi.Native;

namespace VialNewUi.WinUi.Controls;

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
    private KeyGeometryDto? _selectedGeometry;
    private bool _useMacLabels;
    private bool _matrixMode;

    private readonly HashSet<(byte Row, byte Col)> _highlightedKeys = [];
    private readonly Dictionary<(byte Row, byte Col), (Border Border, TextBlock Text)> _keyVisuals = [];
    private bool[][]? _pressedMatrix;
    private HashSet<(byte Row, byte Col)> _testedKeys = [];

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
                RenderKeyboard();
            }
        }
    }

    public KeyboardCanvasControl()
    {
        InitializeComponent();
        ActualThemeChanged += (_, _) => RenderKeyboard();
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
    /// </summary>
    public void UpdateSnapshot(KeyboardSnapshotDto snapshot, bool preserveSelection)
    {
        KeyGeometryDto? previousSelection = preserveSelection ? _selectedGeometry : null;
        _snapshot = snapshot;
        _selectedGeometry = previousSelection;
        RenderKeyboard();
    }

    /// <summary>
    /// Switches the displayed layer without rebuilding unrelated state.
    /// </summary>
    public void SetLayer(int activeLayer)
    {
        _activeLayer = activeLayer;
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
    /// Updates live pressed and previously tested switch states in Matrix Tester mode.
    /// </summary>
    public void UpdateMatrixState(bool[][]? pressed, IReadOnlySet<(byte Row, byte Col)>? tested)
    {
        _pressedMatrix = pressed;
        _testedKeys = tested is null ? [] : new HashSet<(byte Row, byte Col)>(tested);
        ApplyKeyStates();
    }

    /// <summary>
    /// Forces a redraw of keycap labels and colors.
    /// </summary>
    public void RefreshLabels()
    {
        RenderKeyboard();
    }

    private void RenderKeyboard()
    {
        KeyCanvas.Children.Clear();
        _keyVisuals.Clear();
        _selectedElement = null;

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
        foreach (KeyValuePair<(byte Row, byte Col), (Border Border, TextBlock Text)> item in _keyVisuals)
        {
            (byte row, byte col) = item.Key;
            Border border = item.Value.Border;
            TextBlock text = item.Value.Text;

            if (_highlightedKeys.Contains((row, col)))
            {
                border.Background = GetBrush("SystemFillColorCautionBackgroundBrush");
                border.BorderBrush = GetBrush("SystemFillColorCautionBrush");
                border.BorderThickness = new Thickness(2);
                text.Foreground = GetBrush("TextFillColorPrimaryBrush");
                continue;
            }

            if (_matrixMode)
            {
                bool isPressed = _pressedMatrix is not null
                    && row < _pressedMatrix.Length
                    && col < _pressedMatrix[row].Length
                    && _pressedMatrix[row][col];

                if (isPressed)
                {
                    border.Background = GetBrush("AccentFillColorDefaultBrush");
                    border.BorderBrush = GetBrush("AccentFillColorDefaultBrush");
                    border.BorderThickness = new Thickness(2);
                    text.Foreground = GetBrush("TextOnAccentFillColorPrimaryBrush");
                }
                else if (_testedKeys.Contains((row, col)))
                {
                    border.Background = GetBrush("SystemFillColorSuccessBackgroundBrush");
                    border.BorderBrush = GetBrush("SystemFillColorSuccessBrush");
                    border.BorderThickness = new Thickness(2);
                    text.Foreground = GetBrush("TextFillColorPrimaryBrush");
                }
                else
                {
                    border.Background = GetBrush("ControlFillColorDefaultBrush");
                    border.BorderBrush = GetBrush("ControlStrokeColorDefaultBrush");
                    border.BorderThickness = new Thickness(1);
                    text.Foreground = GetBrush("TextFillColorPrimaryBrush");
                }
                continue;
            }

            if (_selectedElement == border)
            {
                border.Background = GetBrush("ControlFillColorTertiaryBrush");
                border.BorderBrush = GetBrush("AccentFillColorDefaultBrush");
                border.BorderThickness = new Thickness(2);
                text.Foreground = GetBrush("TextFillColorPrimaryBrush");
            }
            else
            {
                border.Background = GetBrush("ControlFillColorDefaultBrush");
                border.BorderBrush = GetBrush("ControlStrokeColorDefaultBrush");
                border.BorderThickness = new Thickness(1);
                text.Foreground = GetBrush("TextFillColorPrimaryBrush");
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
                Background = GetBrush("ControlFillColorSecondaryBrush"),
                BorderBrush = GetBrush("ControlStrokeColorDefaultBrush"),
                BorderThickness = new Thickness(1),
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
            Foreground = GetBrush("TextFillColorPrimaryBrush"),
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
            Background = GetBrush("ControlFillColorDefaultBrush"),
            BorderBrush = GetBrush("ControlStrokeColorDefaultBrush"),
            BorderThickness = new Thickness(1),
            Child = textBlock
        };

        _keyVisuals[(row, col)] = (border, textBlock);

        if (_matrixMode)
        {
            ToolTipService.SetToolTip(border, $"Matrix {slotLabel}");
            border.PointerPressed += (_, _) => MatrixKeyClicked?.Invoke(this, (row, col));
        }
        else
        {
            ToolTipService.SetToolTip(border, $"{keycode.QmkId} (0x{keycode.Code:X4}) — {slotLabel}");
            WireInteractiveKey(border, key, "Keycap", slotLabel, keycode);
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
            Foreground = GetBrush("TextFillColorSecondaryBrush"),
            HorizontalAlignment = HorizontalAlignment.Center
        });
        string keycodeDisplay = FormatDisplayLabel(keycode);
        if (string.IsNullOrEmpty(keycodeDisplay))
        {
            keycodeDisplay = "—";
        }
        stack.Children.Add(new TextBlock
        {
            Text = keycodeDisplay,
            FontSize = keycodeDisplay.Length >= 5 ? 10 : 12,
            FontWeight = FontWeights.SemiBold,
            Foreground = GetBrush("TextFillColorPrimaryBrush"),
            HorizontalAlignment = HorizontalAlignment.Center
        });

        var border = new Border
        {
            Width = size,
            Height = size,
            CornerRadius = new CornerRadius(size / 2.0),
            Background = GetBrush("CardBackgroundFillColorDefaultBrush"),
            BorderBrush = GetBrush("AccentFillColorDefaultBrush"),
            BorderThickness = new Thickness(1),
            Child = stack
        };

        ToolTipService.SetToolTip(border, $"{keycode.QmkId} (0x{keycode.Code:X4}) — {slotLabel}");
        WireInteractiveKey(border, key, "Rotary Encoder", slotLabel, keycode);
        ApplyRotation(border, key, key.X, key.Y);

        Canvas.SetLeft(border, left);
        Canvas.SetTop(border, top);
        KeyCanvas.Children.Add(border);

        if (_selectedGeometry is not null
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
        string slotLabel,
        KeycodeLabelDto keycode)
    {
        border.PointerEntered += (_, _) =>
        {
            if (_selectedElement != border && !IsKeyHighlighted(key))
            {
                border.Background = GetBrush("ControlFillColorSecondaryBrush");
            }
        };

        border.PointerExited += (_, _) =>
        {
            if (_selectedElement != border)
            {
                if (IsKeyHighlighted(key))
                {
                    border.Background = GetBrush("SystemFillColorCautionBackgroundBrush");
                }
                else
                {
                    border.Background = kind == "Rotary Encoder"
                        ? GetBrush("CardBackgroundFillColorDefaultBrush")
                        : GetBrush("ControlFillColorDefaultBrush");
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
                    _selectedElement.Background = GetBrush("CardBackgroundFillColorDefaultBrush");
                    _selectedElement.BorderBrush = GetBrush("AccentFillColorDefaultBrush");
                    _selectedElement.BorderThickness = new Thickness(1);
                }
            }

            _selectedGeometry = key;
            _selectedElement = border;
            if (kind == "Rotary Encoder")
            {
                MarkEncoderSelected(border);
            }
            ApplyKeyStates();

            KeySelected?.Invoke(this, new SelectedKeyInfo
            {
                Geometry = key,
                Kind = kind,
                SlotLabel = slotLabel,
                Keycode = keycode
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
        border.Background = GetBrush("ControlFillColorTertiaryBrush");
        border.BorderBrush = GetBrush("AccentFillColorDefaultBrush");
        border.BorderThickness = new Thickness(2);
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

    private string FormatDisplayLabel(KeycodeLabelDto keycode)
    {
        if (string.IsNullOrEmpty(keycode.DisplayText))
        {
            return string.Empty;
        }

        if (!_useMacLabels)
        {
            return keycode.DisplayText;
        }

        return keycode.QmkId switch
        {
            "KC_LGUI" or "KC_RGUI" => "⌘ Cmd",
            "KC_LALT" or "KC_RALT" => "⌥ Opt",
            "KC_LCTL" or "KC_RCTL" => "⌃ Ctrl",
            "KC_LSFT" or "KC_RSFT" => "⇧ Shift",
            "KC_BSPC" => "⌫",
            "KC_ENT" => "↩",
            _ => keycode.DisplayText
        };
    }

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

    private Brush GetBrush(string resourceKey)
    {
        if (Application.Current.Resources.TryGetValue(resourceKey, out object? value) && value is Brush brush)
        {
            return brush;
        }
        return new SolidColorBrush(Microsoft.UI.Colors.Gray);
    }
}
