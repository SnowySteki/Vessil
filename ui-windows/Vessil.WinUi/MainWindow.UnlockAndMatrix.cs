using System.Runtime.InteropServices;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Vessil.WinUi.Native;
using WinRT.Interop;

namespace Vessil.WinUi;

public sealed partial class MainWindow
{
    private async void LockSegment_Checked(object sender, RoutedEventArgs e)
    {
        if (!_initialized || _suppressLockChange || sender is not RadioButton rb || rb.IsChecked != true)
        {
            return;
        }

        await RequestLockStateAsync(unlock: rb == UnlockedSegment);
    }

    private async void MatrixUnlockButton_Click(object sender, RoutedEventArgs e)
    {
        await RequestLockStateAsync(unlock: true);
    }

    private async Task RequestLockStateAsync(bool unlock)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null || _isLockBusy || _isUnlocking)
        {
            UpdateLockBadge();
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Turn off Read-Only Safety to unlock or lock this keyboard.";
            UpdateLockBadge();
            return;
        }

        ulong sid = _sessionId.Value;

        if (_currentSnapshot.IsSideloaded)
        {
            UpdateLockBadge();
            return;
        }

        if (unlock == _currentSnapshot.Unlocked)
        {
            UpdateLockBadge();
            return;
        }

        _isLockBusy = true;
        UpdateSafetyUi();

        if (!unlock)
        {
            StopUnlockPolling(clearHighlights: true);
            StopMatrixPolling();
            try
            {
                await _sessionLock.WaitAsync();
                try
                {
                    if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                    {
                        return;
                    }
                    await Task.Run(() => VialCoreClient.Lock(sid));
                }
                finally
                {
                    _sessionLock.Release();
                }

                if (_sessionId == sid && _currentSnapshot is not null)
                {
                    _currentSnapshot.Unlocked = false;
                    _currentSnapshot.UnlockInProgress = false;
                    StatusText.Text = "Keyboard locked.";
                }
            }
            catch (Exception ex)
            {
                StatusText.Text = $"Could not lock keyboard: {ex.Message}";
            }
            finally
            {
                _isLockBusy = false;
                UpdateSafetyUi();
                QueueFocusMatrixSinkIfActive();
            }
            return;
        }

        // Start unlock sequence and highlight unlock_keys directly on both canvases.
        try
        {
            UnlockPollResultDto poll;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                poll = await Task.Run(() => VialCoreClient.UnlockStart(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null || IsReadOnlyActive)
            {
                return;
            }

            if (poll.Unlocked)
            {
                _currentSnapshot.Unlocked = true;
                _currentSnapshot.UnlockInProgress = false;
                SyncMatrixPollingState();
                StatusText.Text = "Keyboard unlocked.";
                return;
            }

            _isUnlocking = true;
            _unlockMaxCounter = Math.Max((byte)1, poll.Counter);
            _currentSnapshot.UnlockInProgress = true;
            ShowUnlockHighlights();
            UnlockBanner.Visibility = Visibility.Visible;
            UnlockBannerTitle.Text = _isMockSession
                ? "Unlocking virtual keyboard..."
                : BuildUnlockPromptTitle(_currentSnapshot);
            UnlockBannerSubtitle.Text = _isMockSession
                ? "Virtual unlock finishes automatically in about 2 seconds."
                : "Hold those keys together until the bar fills. Release early to reset.";
            UnlockProgressBar.Value = 0;
            UnlockCountdownText.Text = $"{poll.Counter} left";
            _unlockPollTimer.Start();
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not start unlock: {ex.Message}";
        }
        finally
        {
            _isLockBusy = false;
            UpdateSafetyUi();
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void ShowUnlockHighlights()
    {
        if (_currentSnapshot is null)
        {
            return;
        }
        List<(byte Row, byte Col)> coords = _currentSnapshot.UnlockKeys
            .Where(pair => pair.Count >= 2)
            .Select(pair => (pair[0], pair[1]))
            .ToList();
        KeyboardCanvas.SetHighlightedKeys(coords);
        MatrixCanvas.SetHighlightedKeys(coords);
    }

    private static string BuildUnlockPromptTitle(KeyboardSnapshotDto snapshot)
    {
        List<string> labels = [];
        if (snapshot.Keymap.Count > 0)
        {
            foreach (List<byte> pair in snapshot.UnlockKeys)
            {
                if (pair.Count < 2)
                {
                    continue;
                }
                int r = pair[0];
                int c = pair[1];
                if (r < snapshot.Keymap[0].Count && c < snapshot.Keymap[0][r].Count)
                {
                    KeycodeLabelDto kc = snapshot.Keymap[0][r][c];
                    string text = string.IsNullOrEmpty(kc.Label) ? kc.QmkId : kc.Label;
                    labels.Add(text);
                }
            }
        }
        return labels.Count > 0
            ? $"Hold {string.Join(" + ", labels)} on your keyboard..."
            : "Hold the highlighted unlock keys on your keyboard...";
    }


    private void CancelUnlockButton_Click(object sender, RoutedEventArgs e)
    {
        StopUnlockPolling(clearHighlights: true);
        UpdateSafetyUi();
        StatusText.Text = "Stopped waiting for unlock.";
        QueueFocusMatrixSinkIfActive();
    }

    private void StopUnlockPolling(bool clearHighlights)
    {
        _unlockPollTimer.Stop();
        _isUnlocking = false;
        UnlockBanner.Visibility = Visibility.Collapsed;
        if (_currentSnapshot is not null && !_currentSnapshot.Unlocked)
        {
            _currentSnapshot.UnlockInProgress = false;
        }
        if (clearHighlights)
        {
            KeyboardCanvas.SetHighlightedKeys(null);
            MatrixCanvas.SetHighlightedKeys(null);
        }
    }

    private async void UnlockPollTimer_Tick(object? sender, object e)
    {
        if (_isClosing || !_isUnlocking || _isUnlockPollTick || !_sessionId.HasValue || IsReadOnlyActive)
        {
            if (IsReadOnlyActive && _isUnlocking)
            {
                StopUnlockPolling(clearHighlights: true);
                UpdateSafetyUi();
            }
            return;
        }

        _isUnlockPollTick = true;
        ulong sid = _sessionId.Value;

        try
        {
            UnlockPollResultDto poll;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != sid || IsReadOnlyActive)
                {
                    return;
                }
                poll = await Task.Run(() => VialCoreClient.UnlockPoll(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null || !_isUnlocking || IsReadOnlyActive)
            {
                return;
            }

            if (poll.Counter > _unlockMaxCounter)
            {
                _unlockMaxCounter = poll.Counter;
            }

            double pct = Math.Clamp(
                (_unlockMaxCounter - poll.Counter) * 100.0 / Math.Max(1, (int)_unlockMaxCounter),
                0.0,
                100.0);
            UnlockProgressBar.Value = poll.Unlocked ? 100.0 : pct;
            UnlockCountdownText.Text = poll.Unlocked ? "Done" : $"{poll.Counter} left";

            if (poll.Unlocked)
            {
                _currentSnapshot.Unlocked = true;
                _currentSnapshot.UnlockInProgress = false;
                StopUnlockPolling(clearHighlights: true);
                UpdateSafetyUi();
                SyncMatrixPollingState();
                StatusText.Text = "Keyboard unlocked.";
            }
        }
        catch (Exception ex)
        {
            if (_isClosing)
            {
                return;
            }
            StopUnlockPolling(clearHighlights: true);
            UpdateSafetyUi();
            StatusText.Text = $"Unlock polling failed: {ex.Message}";
        }
        finally
        {
            _isUnlockPollTick = false;
        }
    }

    private void SyncMatrixPollingState()
    {
        bool shouldPoll = TabMatrixTester.IsChecked == true
            && _sessionId.HasValue
            && _currentSnapshot?.Unlocked == true;

        if (shouldPoll)
        {
            if (!_matrixPollTimer.IsEnabled)
            {
                _matrixPollTimer.Start();
            }
        }
        else
        {
            StopMatrixPolling();
        }
    }

    private void StopMatrixPolling()
    {
        _matrixPollTimer.Stop();
    }

    private async void MatrixPollTimer_Tick(object? sender, object e)
    {
        if (_isClosing || _isMatrixPolling || !_sessionId.HasValue || _currentSnapshot?.Unlocked != true)
        {
            return;
        }
        if (TabMatrixTester.IsChecked != true)
        {
            StopMatrixPolling();
            return;
        }

        _isMatrixPolling = true;
        ulong sid = _sessionId.Value;

        try
        {
            bool[][] matrix;
            await _sessionLock.WaitAsync();
            try
            {
                matrix = await Task.Run(() => VialCoreClient.PollMatrix(sid));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (_isClosing || _sessionId != sid || _currentSnapshot is null)
            {
                return;
            }

            HashSet<(byte Row, byte Col)> currentPressed = [];
            for (int r = 0; r < matrix.Length; r++)
            {
                for (int c = 0; c < matrix[r].Length; c++)
                {
                    if (matrix[r][c])
                    {
                        var coord = ((byte)r, (byte)c);
                        currentPressed.Add(coord);
                        _testedMatrixKeys.Add(coord);
                    }
                }
            }

            // Skip expensive UI restyling when neither active presses nor tested keys changed.
            if (!currentPressed.SetEquals(_lastMatrixPressed) || _testedMatrixKeys.Count != _lastMatrixTestedCount)
            {
                _lastMatrixPressed = currentPressed;
                MatrixCanvas.UpdateMatrixState(matrix, _testedMatrixKeys);
                UpdateMatrixTestedCounter();
            }
        }
        catch (Exception ex)
        {
            if (_isClosing)
            {
                return;
            }
            StopMatrixPolling();
            StatusText.Text = $"Matrix tester stopped: {ex.Message}";
        }
        finally
        {
            _isMatrixPolling = false;
        }
    }

    private async void MatrixCanvas_MatrixKeyClicked(object? sender, (byte Row, byte Col) coord)
    {
        if (!_isMockSession || !_sessionId.HasValue || _currentSnapshot?.Unlocked != true)
        {
            return;
        }

        ulong sid = _sessionId.Value;
        bool nextPressed = !_mockPressedKeys.Contains(coord);

        try
        {
            await _sessionLock.WaitAsync();
            try
            {
                await Task.Run(() => VialCoreClient.MockSetMatrixKey(sid, coord.Row, coord.Col, nextPressed));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (nextPressed)
            {
                _mockPressedKeys.Add(coord);
                _testedMatrixKeys.Add(coord);
            }
            else
            {
                _mockPressedKeys.Remove(coord);
            }
            StatusText.Text = $"Virtual key ({coord.Row}, {coord.Col}) {(nextPressed ? "pressed" : "released")}.";
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Could not simulate key press: {ex.Message}";
        }
    }

    private async void MatrixResetButton_Click(object sender, RoutedEventArgs e)
    {
        _testedMatrixKeys.Clear();
        _mockPressedKeys.Clear();
        _lastMatrixPressed.Clear();
        _lastMatrixTestedCount = -1;

        if (_isMockSession && _sessionId.HasValue && _currentSnapshot?.Unlocked == true)
        {
            ulong sid = _sessionId.Value;
            byte rows = _currentSnapshot.Rows;
            byte cols = _currentSnapshot.Cols;
            try
            {
                await _sessionLock.WaitAsync();
                try
                {
                    await Task.Run(() =>
                    {
                        for (byte r = 0; r < rows; r++)
                        {
                            for (byte c = 0; c < cols; c++)
                            {
                                VialCoreClient.MockSetMatrixKey(sid, r, c, false);
                            }
                        }
                    });
                }
                finally
                {
                    _sessionLock.Release();
                }
            }
            catch
            {
                // Ignore mock reset errors.
            }
        }
        MatrixCanvas.UpdateMatrixState(null, _testedMatrixKeys);
        UpdateMatrixTestedCounter();
        QueueFocusMatrixSinkIfActive();
    }

    private void UpdateMatrixTestedCounter()
    {
        if (_lastMatrixTestedCount == _testedMatrixKeys.Count)
        {
            return;
        }
        _lastMatrixTestedCount = _testedMatrixKeys.Count;
        MatrixTestedCounterText.Text = $"Tested: {_testedMatrixKeys.Count} / {_totalPhysicalMatrixKeys} keys";
    }


    private void MainWindow_Activated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated)
        {
            // Avoid dangling held keys if the user Alt-Tabs away while recording a macro.
            MacroEditor.StopRecordingIfActive();
        }
        else
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void RootGrid_SuppressMatrixKey(object sender, KeyRoutedEventArgs e)
    {
        if (IsMatrixInputSuppressed)
        {
            e.Handled = true;
        }
    }

    private void RootGrid_CharacterReceived(UIElement sender, CharacterReceivedRoutedEventArgs args)
    {
        if (IsMatrixInputSuppressed)
        {
            args.Handled = true;
        }
    }

    private void RootGrid_ProcessKeyboardAccelerators(UIElement sender, ProcessKeyboardAcceleratorEventArgs args)
    {
        if (IsMatrixInputSuppressed)
        {
            args.Handled = true;
        }
    }

    private void RootGrid_ContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        // Block keyboard-triggered context menus (Menu/Apps key, Shift+F10) without blocking mouse right-clicks.
        if (IsMatrixInputSuppressed && !args.TryGetPosition(RootGrid, out _))
        {
            args.Handled = true;
        }
    }

    private void FocusManager_GettingFocus(object? sender, GettingFocusEventArgs args)
    {
        // Cancel keyboard-driven focus changes (Tab, Shift+Tab, arrow keys) while Matrix Tester is open.
        if (IsMatrixInputSuppressed && args.InputDevice == FocusInputDeviceKind.Keyboard)
        {
            args.TryCancel();
        }
    }

    private void UpdateMatrixInputIsolation(bool active)
    {
        RefreshMatrixInputSuppressedCache();
        AccessKeyManager.AreKeyTipsEnabled = !active;
        if (active)
        {
            AccessKeyManager.ExitDisplayMode();
            QueueFocusMatrixSinkIfActive();
        }
    }

    private void ParkFocusOnMatrixSinkIfActive()
    {
        if (IsMatrixInputSuppressed && MatrixTesterView.Visibility == Visibility.Visible)
        {
            MatrixCanvas.Focus(FocusState.Programmatic);
        }
    }

    private void QueueFocusMatrixSinkIfActive()
    {
        if (!IsMatrixInputSuppressed)
        {
            return;
        }

        ParkFocusOnMatrixSinkIfActive();
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, ParkFocusOnMatrixSinkIfActive);
    }

    private void InstallWindowSubclass()
    {
        nint hwnd = WindowNative.GetWindowHandle(this);
        if (hwnd == 0 || _subclassInstalled)
        {
            return;
        }

        // Keep the delegate alive in a field so the GC never collects it while installed.
        _windowSubclassProc = MainWindowSubclassProc;
        if (SetWindowSubclass(hwnd, _windowSubclassProc, MatrixInputSubclassId, 0))
        {
            _subclassHwnd = hwnd;
            _subclassInstalled = true;
        }
    }

    private void UninstallWindowSubclass()
    {
        if (!_subclassInstalled || _subclassHwnd == 0 || _windowSubclassProc is null)
        {
            return;
        }

        RemoveWindowSubclass(_subclassHwnd, _windowSubclassProc, MatrixInputSubclassId);
        _subclassInstalled = false;
        _subclassHwnd = 0;
        _windowSubclassProc = null;
    }

    private nint MainWindowSubclassProc(
        nint hWnd,
        uint uMsg,
        nuint wParam,
        nint lParam,
        nuint uIdSubclass,
        nuint dwRefData)
    {
        if (uMsg == WmNcDestroy)
        {
            UninstallWindowSubclass();
            return DefSubclassProc(hWnd, uMsg, wParam, lParam);
        }

        // Fast USB plug/unplug detection (catches quick replugs within the 2.5s timer window).
        if (uMsg == WmDeviceChange && wParam == DbtDevnodesChanged && _initialized && !_isClosing)
        {
            DispatcherQueue.TryEnqueue(() =>
            {
                if (!_isClosing)
                {
                    _usbDebounceTimer.Stop();
                    _usbDebounceTimer.Start();
                }
            });
        }

        if (_isMatrixInputSuppressed)
        {
            if (uMsg == WmSysCommand)
            {
                nuint cmd = wParam & 0xFFF0;
                if (cmd == ScKeyMenu)
                {
                    return 0;
                }

                // Block keyboard Alt+F4 while still letting the window close button and Close() work.
                if (cmd == ScClose
                    && lParam == 0
                    && (GetKeyState(VkMenu) & 0x8000) != 0
                    && (GetKeyState(VkF4) & 0x8000) != 0)
                {
                    return 0;
                }
            }
            else if (uMsg == WmMenuChar)
            {
                return MncCloseResult;
            }
            else if (uMsg is WmKeyDown or WmKeyUp or WmChar or WmSysKeyDown or WmSysKeyUp or WmSysChar)
            {
                return 0;
            }
        }

        return DefSubclassProc(hWnd, uMsg, wParam, lParam);
    }


    private delegate nint SubclassProc(
        nint hWnd,
        uint uMsg,
        nuint wParam,
        nint lParam,
        nuint uIdSubclass,
        nuint dwRefData);

    [DllImport("comctl32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetWindowSubclass(
        nint hWnd,
        SubclassProc pfnSubclass,
        nuint uIdSubclass,
        nuint dwRefData);

    [DllImport("comctl32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RemoveWindowSubclass(
        nint hWnd,
        SubclassProc pfnSubclass,
        nuint uIdSubclass);

    [DllImport("comctl32.dll")]
    private static extern nint DefSubclassProc(nint hWnd, uint uMsg, nuint wParam, nint lParam);

    [DllImport("user32.dll")]
    private static extern short GetKeyState(int nVirtKey);
}
