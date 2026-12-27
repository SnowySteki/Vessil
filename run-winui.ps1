# Builds the Rust core DLL + WinUI 3 prototype and launches the Windows app.
$ErrorActionPreference = "Stop"

# Auto-detect MSVC Build Tools if link.exe is not already on PATH.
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

Write-Host "==> Building Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
cargo build -p vial-ffi
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> Building WinUI 3 app..." -ForegroundColor Cyan
$proj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
dotnet build $proj -p:Platform=x64 -r win-x64 --no-restore
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = "ui-windows\VialNewUi.WinUi\bin\x64\Debug\net8.0-windows10.0.19041.0\win-x64\VialNewUi.WinUi.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Could not find built executable at $exe" -ForegroundColor Red
    exit 1
}

Write-Host "==> Launching Vial-NewUI..." -ForegroundColor Green
Start-Process -FilePath $exe
