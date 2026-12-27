# Builds the real Windows Release binary and runs an automated smoke test in an isolated temp data folder.
# Verifies clean startup, theme cycling (Light -> Dark -> System), RAM/startup metrics,
# valid versioned settings.json, empty/absent error.log, exit code 0, and zero leftover processes.
$ErrorActionPreference = "Stop"

# Auto-detect MSVC Build Tools and Windows SDK when link.exe is not already on PATH.
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $msvcRoot = "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC"
    if (-not (Test-Path $msvcRoot)) {
        $msvcRoot = "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC"
    }
    $sdkRoot = "C:\Program Files (x86)\Windows Kits\10"
    if ((Test-Path $msvcRoot) -and (Test-Path "$sdkRoot\Include")) {
        $msvcDir = Get-ChildItem $msvcRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
        $sdkVer = Get-ChildItem "$sdkRoot\Include" -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($msvcDir -and $sdkVer) {
            $env:PATH = "$($msvcDir.FullName)\bin\Hostx64\x64;$sdkRoot\bin\$($sdkVer.Name)\x64;$env:PATH"
            $env:INCLUDE = "$($msvcDir.FullName)\include;$sdkRoot\Include\$($sdkVer.Name)\ucrt;$sdkRoot\Include\$($sdkVer.Name)\um;$sdkRoot\Include\$($sdkVer.Name)\shared;$sdkRoot\Include\$($sdkVer.Name)\winrt"
            $env:LIB = "$($msvcDir.FullName)\lib\x64;$sdkRoot\Lib\$($sdkVer.Name)\ucrt\x64;$sdkRoot\Lib\$($sdkVer.Name)\um\x64"
        }
    }
}

Write-Host "==> Building Release Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
cargo build --release -p vial-ffi
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Building Release WinUI 3 app..." -ForegroundColor Cyan
$proj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
dotnet build $proj -c Release -p:Platform=x64 -r win-x64 --no-restore
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $PSScriptRoot "ui-windows\VialNewUi.WinUi\bin\x64\Release\net8.0-windows10.0.19041.0\win-x64\VialNewUi.WinUi.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Could not find Release executable at $exe" -ForegroundColor Red
    exit 1
}

$tempDir = Join-Path $env:TEMP "vial-newui-smoke-$PID"
$reportPath = Join-Path $tempDir "smoke-report.json"
$settingsPath = Join-Path $tempDir "settings.json"
$errorLogPath = Join-Path $tempDir "error.log"

New-Item -ItemType Directory -Path $tempDir -Force | Out-Null

try {
    Write-Host "==> Running Release smoke test (virtual keyboard + theme cycle + clean exit)..." -ForegroundColor Cyan
    $proc = Start-Process -FilePath $exe `
        -ArgumentList @("--smoke-test", "--data-dir", "`"$tempDir`"", "--smoke-report", "`"$reportPath`"") `
        -PassThru

    $exited = $proc.WaitForExit(20000)
    if (-not $exited) {
        Write-Host "Smoke test timed out after 20 seconds." -ForegroundColor Red
        try { $proc.Kill() } catch { }
        exit 1
    }

    if ($proc.ExitCode -ne 0) {
        Write-Host "Smoke test exited with non-zero code: $($proc.ExitCode)" -ForegroundColor Red
        if (Test-Path $errorLogPath) {
            Write-Host "--- error.log ---" -ForegroundColor Yellow
            Get-Content $errorLogPath | Write-Host
        }
        exit 1
    }

    # Verify zero leftover processes pointing to the Release executable.
    $exeFull = (Resolve-Path $exe).Path
    $leftovers = Get-Process -Name "VialNewUi.WinUi" -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -eq $exeFull } catch { $false }
    }
    if ($leftovers) {
        Write-Host "Found leftover VialNewUi.WinUi process(es) after exit." -ForegroundColor Red
        exit 1
    }

    # Verify error.log is absent or empty.
    if ((Test-Path $errorLogPath) -and ((Get-Item $errorLogPath).Length -gt 0)) {
        Write-Host "Smoke test produced non-empty error.log:" -ForegroundColor Red
        Get-Content $errorLogPath | Write-Host
        exit 1
    }

    # Verify settings.json exists and is valid version 1 JSON.
    if (-not (Test-Path $settingsPath)) {
        Write-Host "Smoke test did not write settings.json at $settingsPath" -ForegroundColor Red
        exit 1
    }
    $settings = Get-Content $settingsPath -Raw | ConvertFrom-Json
    if ($settings.version -ne 1) {
        Write-Host "Unexpected settings.json version: $($settings.version)" -ForegroundColor Red
        exit 1
    }

    # Verify smoke report JSON.
    if (-not (Test-Path $reportPath)) {
        Write-Host "Smoke test did not produce report at $reportPath" -ForegroundColor Red
        exit 1
    }
    $report = Get-Content $reportPath -Raw | ConvertFrom-Json
    if (-not $report.themeCyclesOk) {
        Write-Host "Theme cycle check failed: $($report.error)" -ForegroundColor Red
        exit 1
    }

    Write-Host "==> Release smoke test PASSED!" -ForegroundColor Green
    Write-Host "    Core version : $($report.coreVersion)"
    Write-Host "    Device       : $($report.deviceName)"
    Write-Host "    Startup      : $($report.startupMs) ms"
    Write-Host "    RAM (WS)     : $($report.ramMb) MB"
    Write-Host "    DPI scale    : $($report.scalePercent)%"
    Write-Host "    Theme cycle  : OK (Light -> Dark -> System)"
    Write-Host "    settings.json: OK (version $($settings.version))"
    Write-Host "    error.log    : Empty / absent"
    Write-Host "    Clean exit   : Exit code 0, zero leftover processes"
}
finally {
    if (Test-Path $tempDir) {
        Remove-Item -Path $tempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
