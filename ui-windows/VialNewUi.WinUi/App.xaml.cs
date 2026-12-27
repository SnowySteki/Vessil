using System.Diagnostics;
using Microsoft.UI.Xaml;
using VialNewUi.WinUi.Native;

namespace VialNewUi.WinUi;

/// <summary>
/// WinUI 3 application entry point. Measures startup time, logs crashes safely,
/// releases open HID sessions on exit, and supports automated smoke-test flags.
/// </summary>
public partial class App : Application
{
    private readonly Stopwatch _startupTimer = Stopwatch.StartNew();
    private Window? _window;

    public App()
    {
        InitializeComponent();

        UnhandledException += App_UnhandledException;
        AppDomain.CurrentDomain.UnhandledException += CurrentDomain_UnhandledException;
        TaskScheduler.UnobservedTaskException += TaskScheduler_UnobservedTaskException;
        AppDomain.CurrentDomain.ProcessExit += CurrentDomain_ProcessExit;
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        SmokeTestOptions? smokeTest = ParseCommandLineArgs();
        _window = new MainWindow(_startupTimer, smokeTest);
        _window.Activate();
    }

    private static SmokeTestOptions? ParseCommandLineArgs()
    {
        string[] cmdArgs = Environment.GetCommandLineArgs();
        bool isSmokeTest = false;
        string? reportPath = null;

        for (int i = 1; i < cmdArgs.Length; i++)
        {
            string arg = cmdArgs[i];
            if (string.Equals(arg, "--data-dir", StringComparison.OrdinalIgnoreCase) && i + 1 < cmdArgs.Length)
            {
                AppStorage.SetCustomDataDirectory(cmdArgs[++i]);
            }
            else if (string.Equals(arg, "--smoke-test", StringComparison.OrdinalIgnoreCase))
            {
                isSmokeTest = true;
            }
            else if (string.Equals(arg, "--smoke-report", StringComparison.OrdinalIgnoreCase) && i + 1 < cmdArgs.Length)
            {
                reportPath = Path.GetFullPath(cmdArgs[++i]);
            }
        }

        return isSmokeTest ? new SmokeTestOptions(reportPath) : null;
    }

    private void App_UnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        AppLog.LogError("XamlUnhandledException", e.Exception, e.Message);
        CloseSessionsBestEffort();
    }

    private void CurrentDomain_UnhandledException(object sender, System.UnhandledExceptionEventArgs e)
    {
        AppLog.LogError(
            "AppDomainUnhandledException",
            e.ExceptionObject as Exception,
            e.IsTerminating ? "Terminating process" : "Non-terminating");
        CloseSessionsBestEffort();
    }

    private void TaskScheduler_UnobservedTaskException(object? sender, UnobservedTaskExceptionEventArgs e)
    {
        AppLog.LogError("UnobservedTaskException", e.Exception);
        e.SetObserved();
    }

    private void CurrentDomain_ProcessExit(object? sender, EventArgs e)
    {
        CloseSessionsBestEffort();
    }

    private static void CloseSessionsBestEffort()
    {
        try
        {
            VialCoreClient.CloseAllSessions();
        }
        catch
        {
            // Ignore shutdown cleanup errors.
        }
    }
}
