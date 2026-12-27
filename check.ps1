# Fast project check: formatting, linter (warnings as errors), unit tests, Rust DLL, and WinUI 3 build.
$ErrorActionPreference = "Stop"

Push-Location $PSScriptRoot
try {
    . (Join-Path $PSScriptRoot "scripts\init-msvc.ps1")

    Write-Host "==> Checking code formatting (cargo fmt)..." -ForegroundColor Cyan
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Formatting check failed. Run 'cargo fmt --all' to fix." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    Write-Host "==> Running linter (cargo clippy, warnings as errors)..." -ForegroundColor Cyan
    cargo clippy --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Clippy check failed." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    Write-Host "==> Running unit tests (cargo test)..." -ForegroundColor Cyan
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Tests failed." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    Write-Host "==> Building Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
    cargo build -p vial-ffi
    if ($LASTEXITCODE -ne 0) {
        Write-Host "vial-ffi build failed." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    $winUiProj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
    if (-not (Test-Path $winUiProj)) {
        Write-Host "WinUI 3 project not found at $winUiProj." -ForegroundColor Red
        exit 1
    }

    Write-Host "==> Building WinUI 3 app (warnings as errors)..." -ForegroundColor Cyan
    dotnet build $winUiProj -p:Platform=x64 -r win-x64 --no-restore
    if ($LASTEXITCODE -ne 0) {
        Write-Host "WinUI 3 build failed." -ForegroundColor Red
        exit $LASTEXITCODE
    }

    Write-Host "==> All checks passed!" -ForegroundColor Green
}
finally {
    Pop-Location
}
