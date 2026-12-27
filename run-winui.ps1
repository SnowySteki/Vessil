# Builds the Rust core DLL + WinUI 3 app and launches Vessil locally.
$ErrorActionPreference = "Stop"

Push-Location $PSScriptRoot
try {
    . (Join-Path $PSScriptRoot "scripts\init-msvc.ps1")

    Write-Host "==> Building Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
    cargo build -p vial-ffi
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "==> Building WinUI 3 app..." -ForegroundColor Cyan
    $proj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
    dotnet build $proj -p:Platform=x64 -r win-x64 --no-restore
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $exe = "ui-windows\VialNewUi.WinUi\bin\x64\Debug\net8.0-windows10.0.19041.0\win-x64\Vessil.exe"
    if (-not (Test-Path $exe)) {
        Write-Host "Could not find built executable at $exe" -ForegroundColor Red
        exit 1
    }

    Write-Host "==> Launching Vessil..." -ForegroundColor Green
    Start-Process -FilePath $exe
}
finally {
    Pop-Location
}
