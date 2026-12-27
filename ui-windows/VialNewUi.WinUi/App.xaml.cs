using System.Diagnostics;
using Microsoft.UI.Xaml;

namespace VialNewUi.WinUi;

/// <summary>
/// WinUI 3 application entry point. Measures startup time so Step 2B can track responsiveness.
/// </summary>
public partial class App : Application
{
    private readonly Stopwatch _startupTimer = Stopwatch.StartNew();
    private Window? _window;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _window = new MainWindow(_startupTimer);
        _window.Activate();
    }
}
