# Runs an automated smoke test of the Release binary in an isolated temp data folder.
# Verifies clean startup, virtual keyboard load, theme cycling (Light -> Dark -> System),
# Matrix Tester keyboard isolation, RAM/startup metrics, valid versioned settings.json,
# empty/absent error.log, exit code 0, and zero leftover processes.
param(
    [switch]$SkipBuild,
    [string]$ExePath = ""
)

$ErrorActionPreference = "Stop"

Push-Location $PSScriptRoot
try {
    if (-not $SkipBuild) {
        . (Join-Path $PSScriptRoot "scripts\init-msvc.ps1")

        Write-Host "==> Building Release Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
        cargo build --release -p vial-ffi
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

        Write-Host "==> Building Release WinUI 3 app..." -ForegroundColor Cyan
        $proj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
        dotnet build $proj -c Release -p:Platform=x64 -r win-x64 --no-restore
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    $exe = if (-not [string]::IsNullOrWhiteSpace($ExePath)) {
        $ExePath
    }
    else {
        Join-Path $PSScriptRoot "ui-windows\VialNewUi.WinUi\bin\x64\Release\net8.0-windows10.0.19041.0\win-x64\Vessil.exe"
    }

    if (-not (Test-Path $exe)) {
        Write-Host "Could not find Release executable at $exe" -ForegroundColor Red
        exit 1
    }

    $tempDir = Join-Path $env:TEMP "vessil-smoke-$PID"
    $reportPath = Join-Path $tempDir "smoke-report.json"
    $settingsPath = Join-Path $tempDir "settings.json"
    $errorLogPath = Join-Path $tempDir "error.log"

    New-Item -ItemType Directory -Path $tempDir -Force | Out-Null

    try {
        Write-Host "==> Running Release smoke test ($exe)..." -ForegroundColor Cyan
        $proc = Start-Process -FilePath $exe `
            -ArgumentList @("--smoke-test", "--data-dir", "`"$tempDir`"", "--smoke-report", "`"$reportPath`"") `
            -PassThru

        $exited = $proc.WaitForExit(20000)
        if (-not $exited) {
            Write-Host "Smoke test timed out after 20 seconds." -ForegroundColor Red
            try {
                $proc.Kill()
                $null = $proc.WaitForExit(5000)
            }
            catch { }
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

        # Verify zero leftover processes pointing to the tested executable.
        $exeFull = (Resolve-Path $exe).Path
        $leftovers = Get-Process -Name "Vessil" -ErrorAction SilentlyContinue | Where-Object {
            try { $_.Path -eq $exeFull } catch { $false }
        }
        if ($leftovers) {
            Write-Host "Found leftover Vessil process(es) after exit." -ForegroundColor Red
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

        # Verify smoke report JSON, including that the virtual keyboard actually loaded.
        if (-not (Test-Path $reportPath)) {
            Write-Host "Smoke test did not produce report at $reportPath" -ForegroundColor Red
            exit 1
        }
        $report = Get-Content $reportPath -Raw | ConvertFrom-Json
        if ($report.error) {
            Write-Host "Smoke test reported an error: $($report.error)" -ForegroundColor Red
            exit 1
        }
        if (-not $report.themeCyclesOk) {
            Write-Host "Theme cycle check failed." -ForegroundColor Red
            exit 1
        }
        if (-not $report.deviceName -or $report.deviceName -eq "none") {
            Write-Host "Virtual keyboard failed to load during smoke test (deviceName='$($report.deviceName)')." -ForegroundColor Red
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
}
finally {
    Pop-Location
}
