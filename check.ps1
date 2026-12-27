# Fast project check: formatting, linter (warnings as errors), and unit tests.
$ErrorActionPreference = "Stop"

# If link.exe is not already on PATH, locate installed MSVC Build Tools and Windows SDK automatically.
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
if (Test-Path $winUiProj) {
    Write-Host "==> Building WinUI 3 app (warnings as errors)..." -ForegroundColor Cyan
    dotnet build $winUiProj -p:Platform=x64 -r win-x64 --no-restore
    if ($LASTEXITCODE -ne 0) {
        Write-Host "WinUI 3 build failed." -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

Write-Host "==> All checks passed!" -ForegroundColor Green
