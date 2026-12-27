using Microsoft.UI.Xaml;

namespace VialNewUi.WinUi;

/// <summary>
/// Looks up shared XAML styles that use {ThemeResource} setters.
/// Assigning a style keeps controls synced automatically whenever the user switches Light/Dark mode,
/// unlike reading raw brushes once in C# (which freezes the old theme color).
/// </summary>
public static class ThemeStyles
{
    public static Style? Get(string key) =>
        Application.Current.Resources.TryGetValue(key, out object? value) && value is Style style
            ? style
            : null;
}
