using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using VialNewUi.WinUi.Native;

namespace VialNewUi.WinUi.Controls;

/// <summary>
/// Shared searchable keycode picker dialog with raw QMK ("Any") entry and optional Clear (KC_NO).
/// </summary>
public static class KeycodePickerDialog
{
    public static async Task<KeycodeLabelDto?> ShowAsync(
        XamlRoot xamlRoot,
        string title,
        List<KeycodeCategoryDto> catalog,
        uint vialProtocol,
        bool useMacLabels,
        KeycodeLabelDto? initial,
        bool allowClear = true,
        ElementTheme requestedTheme = ElementTheme.Default)
    {
        using IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog();
        if (dialogScope is null)
        {
            return null;
        }

        var searchBox = new TextBox
        {
            PlaceholderText = "Search keycodes..."
        };
        var list = new ListView
        {
            Height = 240,
            SelectionMode = ListViewSelectionMode.Single
        };
        var rawInput = new TextBox
        {
            PlaceholderText = "Raw QMK code (e.g. KC_A, LCTL(KC_C), MO(1), 0x0004)",
            Text = initial?.QmkId ?? string.Empty
        };
        var preview = new TextBlock
        {
            FontSize = 12,
            Text = initial is null
                ? "Select a keycode above or type a raw QMK code."
                : $"Selected: {initial.QmkId} (0x{initial.Code:X4})",
            Style = ThemeStyles.Get("SecondaryTextStyle")
        };

        List<KeycodeEntryDto> allKeys = catalog
            .SelectMany(c => c.Keycodes)
            .ToList();

        KeycodeLabelDto? chosen = initial;
        bool suppressTextSync = false;

        void Populate(string query)
        {
            list.Items.Clear();
            string q = query.Trim();
            IEnumerable<KeycodeEntryDto> matches = string.IsNullOrEmpty(q)
                ? allKeys.Take(120)
                : allKeys.Where(k =>
                    k.QmkId.Contains(q, StringComparison.OrdinalIgnoreCase)
                    || k.GetDisplayLabel(useMacLabels).Contains(q, StringComparison.OrdinalIgnoreCase)
                    || k.Aliases.Any(a => a.Contains(q, StringComparison.OrdinalIgnoreCase))).Take(120);

            foreach (KeycodeEntryDto entry in matches)
            {
                list.Items.Add(new KeyItem(entry, useMacLabels));
            }
        }

        Populate(string.Empty);
        searchBox.TextChanged += (_, _) => Populate(searchBox.Text);

        list.SelectionChanged += (_, _) =>
        {
            if (list.SelectedItem is KeyItem item)
            {
                chosen = new KeycodeLabelDto
                {
                    Code = item.Entry.Code,
                    QmkId = item.Entry.QmkId,
                    Label = item.Entry.Code == 0 ? string.Empty : item.Entry.GetDisplayLabel(useMacLabels)
                };
                suppressTextSync = true;
                rawInput.Text = item.Entry.QmkId;
                suppressTextSync = false;
                preview.Text = $"Selected: {chosen.QmkId} (0x{chosen.Code:X4})";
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
                KeycodeLabelDto parsed = VialCoreClient.ParseKeycodeForProtocol(rawInput.Text, vialProtocol);
                chosen = parsed;
                preview.Text = $"Selected: {parsed.QmkId} (0x{parsed.Code:X4})";
            }
            catch (Exception ex)
            {
                chosen = null;
                preview.Text = ex.Message;
            }
        };

        var panel = new StackPanel { Spacing = 8, Width = 440 };
        panel.Children.Add(searchBox);
        panel.Children.Add(list);
        panel.Children.Add(rawInput);
        panel.Children.Add(preview);

        var dialog = new ContentDialog
        {
            Title = title,
            Content = panel,
            PrimaryButtonText = "Apply",
            SecondaryButtonText = allowClear ? "Clear (KC_NO)" : null,
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
            IsPrimaryButtonEnabled = chosen is not null,
            RequestedTheme = requestedTheme,
            XamlRoot = xamlRoot
        };

        list.SelectionChanged += (_, _) => dialog.IsPrimaryButtonEnabled = chosen is not null;
        rawInput.TextChanged += (_, _) => dialog.IsPrimaryButtonEnabled = chosen is not null;

        ContentDialogResult result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Secondary && allowClear)
        {
            return new KeycodeLabelDto { Code = 0, QmkId = "KC_NO", Label = string.Empty };
        }
        return result == ContentDialogResult.Primary ? chosen : null;
    }

    private sealed class KeyItem(KeycodeEntryDto entry, bool useMac)
    {
        public KeycodeEntryDto Entry { get; } = entry;
        public override string ToString() => $"{Entry.GetDisplayLabel(useMac)}   ({Entry.QmkId})";
    }
}
