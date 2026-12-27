namespace VialNewUi.WinUi;

/// <summary>
/// Coordinates modal ContentDialogs and OS file pickers across the whole window so
/// WinUI 3 never throws on overlapping dialogs and background USB polling stays paused.
/// </summary>
public static class UiDialogGate
{
    private static int _openCount;
    private static int _contentDialogOpen;

    public static event EventHandler? Changed;

    public static bool IsAnyOpen => Volatile.Read(ref _openCount) > 0;

    /// <summary>
    /// Attempts to claim the exclusive WinUI ContentDialog slot. Returns null if another dialog is open.
    /// </summary>
    public static IDisposable? TryEnterContentDialog()
    {
        if (Interlocked.CompareExchange(ref _contentDialogOpen, 1, 0) != 0)
        {
            return null;
        }
        Interlocked.Increment(ref _openCount);
        Changed?.Invoke(null, EventArgs.Empty);
        return new Scope(isContentDialog: true);
    }

    /// <summary>
    /// Tracks an open OS file picker so USB polling and Matrix Tester input stay paused.
    /// </summary>
    public static IDisposable EnterPicker()
    {
        Interlocked.Increment(ref _openCount);
        Changed?.Invoke(null, EventArgs.Empty);
        return new Scope(isContentDialog: false);
    }

    private sealed class Scope(bool isContentDialog) : IDisposable
    {
        private int _disposed;

        public void Dispose()
        {
            if (Interlocked.Exchange(ref _disposed, 1) != 0)
            {
                return;
            }
            if (isContentDialog)
            {
                Interlocked.Exchange(ref _contentDialogOpen, 0);
            }
            Interlocked.Decrement(ref _openCount);
            Changed?.Invoke(null, EventArgs.Empty);
        }
    }
}
