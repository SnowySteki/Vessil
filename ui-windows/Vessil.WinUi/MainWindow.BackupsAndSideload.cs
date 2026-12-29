using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Vessil.WinUi.Native;
using Windows.Storage;
using Windows.Storage.Pickers;
using WinRT.Interop;

namespace Vessil.WinUi;

public sealed partial class MainWindow
{
    private async void SaveVilButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            return;
        }

        ulong expectedSid = _sessionId.Value;
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileSavePicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                    SuggestedFileName = $"{SanitizeFileName(_currentSnapshot.Name)}.vil"
                };
                picker.FileTypeChoices.Add("Vial Backup", [".vil"]);
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSaveFileAsync();
            }

            if (file is null || _isClosing || _sessionId != expectedSid)
            {
                return;
            }

            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != expectedSid)
                {
                    return;
                }
                await Task.Run(() => VialCoreClient.SaveVil(expectedSid, file.Path));
            }
            finally
            {
                _sessionLock.Release();
            }
            StatusText.Text = $"Saved backup to {file.Name}.";
        }
        catch (Exception ex)
        {
            AppLog.LogError("SaveVil", ex);
            ShowError($"Could not save .vil backup: {ex.Message}");
            StatusText.Text = "Failed to save .vil backup.";
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private async void LoadVilButton_Click(object sender, RoutedEventArgs e)
    {
        if (!_sessionId.HasValue || _currentSnapshot is null)
        {
            return;
        }
        if (IsReadOnlyActive)
        {
            StatusText.Text = "Read-Only Safety is ON — turn it off to restore a .vil backup.";
            QueueFocusMatrixSinkIfActive();
            return;
        }

        ulong expectedSid = _sessionId.Value;
        string expectedName = _currentSnapshot.Name;
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileOpenPicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary
                };
                picker.FileTypeFilter.Add(".vil");
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSingleFileAsync();
            }

            if (file is null || _isClosing || _sessionId != expectedSid || IsReadOnlyActive)
            {
                return;
            }

            if (!_isMockSession)
            {
                ContentDialogResult confirmResult;
                using (IDisposable? dialogScope = UiDialogGate.TryEnterContentDialog())
                {
                    if (dialogScope is null)
                    {
                        return;
                    }
                    var confirm = new ContentDialog
                    {
                        Title = "Restore .vil Backup?",
                        Content = $"This will write any changed keys, encoders, and layout options from '{file.Name}' directly to {expectedName}.",
                        PrimaryButtonText = "Restore",
                        CloseButtonText = "Cancel",
                        DefaultButton = ContentDialogButton.Close,
                        RequestedTheme = RootGrid.ActualTheme,
                        XamlRoot = RootGrid.XamlRoot
                    };
                    confirmResult = await confirm.ShowAsync();
                }

                if (confirmResult != ContentDialogResult.Primary || _isClosing || _sessionId != expectedSid || IsReadOnlyActive)
                {
                    return;
                }
            }

            LoadVilResultDto? result = null;
            await _sessionLock.WaitAsync();
            try
            {
                if (_isClosing || _sessionId != expectedSid || IsReadOnlyActive)
                {
                    return;
                }
                result = await Task.Run(() => VialCoreClient.LoadVil(expectedSid, file.Path, ignoreUid: false));
            }
            finally
            {
                _sessionLock.Release();
            }

            if (result is null || _isClosing || _sessionId != expectedSid)
            {
                return;
            }

            _currentSnapshot = result.Snapshot;
            _selectedKeyInfo = null;
            SelectedKeyTitle.Text = "Click any key or rotary encoder above to select it.";
            SelectedKeySubtitle.Text = string.Empty;
            InitLayoutOptionValues(result.Snapshot);
            BuildLayoutOptionsUi(result.Snapshot);
            KeyboardCanvas.SetKeyboard(result.Snapshot, _activeLayer, _selectedLayoutOptions);
            MatrixCanvas.SetKeyboard(result.Snapshot, 0, _selectedLayoutOptions);
            MacroEditor.UpdateFromSnapshot(result.Snapshot);
            DynamicEntriesView.UpdateFromSnapshot(result.Snapshot);
            QmkSettingsView.UpdateFromSnapshot(result.Snapshot);
            LightingEditor.UpdateSnapshot(result.Snapshot, _selectedLayoutOptions);

            RestoreSummaryDto s = result.Summary;
            List<string> parts =
            [
                $"{s.KeysUpdated} keys",
                $"{s.EncodersUpdated} encoders"
            ];
            if (s.LayoutOptionsUpdated)
            {
                parts.Add("layout options");
            }
            if (s.MacrosUpdated > 0)
            {
                parts.Add($"{s.MacrosUpdated} macros");
            }
            if (s.TapDancesUpdated > 0)
            {
                parts.Add($"{s.TapDancesUpdated} tap dances");
            }
            if (s.CombosUpdated > 0)
            {
                parts.Add($"{s.CombosUpdated} combos");
            }
            if (s.KeyOverridesUpdated > 0)
            {
                parts.Add($"{s.KeyOverridesUpdated} overrides");
            }
            if (s.AltRepeatKeysUpdated > 0)
            {
                parts.Add($"{s.AltRepeatKeysUpdated} alt repeats");
            }
            if (s.SettingsUpdated > 0)
            {
                parts.Add($"{s.SettingsUpdated} settings");
            }
            string tail = s.MacrosSkippedLocked
                ? " (unlock keyboard to restore macros)."
                : (s.SkippedOutOfBounds > 0 ? $" ({s.SkippedOutOfBounds} out-of-bounds skipped)." : ".");
            StatusText.Text = $"Restored {string.Join(", ", parts)}{tail}";
        }
        catch (Exception ex)
        {
            AppLog.LogError("LoadVil", ex);
            ShowError($"Could not load .vil backup: {ex.Message}");
            StatusText.Text = "Failed to restore .vil backup.";
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

    private static string SanitizeFileName(string name)
    {
        char[] invalid = Path.GetInvalidFileNameChars();
        string cleaned = new string(name.Select(ch => invalid.Contains(ch) ? '_' : ch).ToArray()).Trim();
        return string.IsNullOrEmpty(cleaned) ? "keyboard" : cleaned;
    }

    private async void SideloadJsonButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            StorageFile? file;
            using (UiDialogGate.EnterPicker())
            {
                var picker = new FileOpenPicker
                {
                    SuggestedStartLocation = PickerLocationId.DocumentsLibrary
                };
                picker.FileTypeFilter.Add(".json");
                InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

                file = await picker.PickSingleFileAsync();
            }

            if (file is null || _isClosing)
            {
                return;
            }

            await LoadSelectedDeviceAsync(sideloadJsonPath: file.Path);
        }
        catch (Exception ex)
        {
            AppLog.LogError("SideloadJson", ex);
            ShowError($"Could not sideload VIA JSON: {ex.Message}");
        }
        finally
        {
            QueueFocusMatrixSinkIfActive();
        }
    }

}
