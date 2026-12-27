# Packages the Windows x64 Release build into dist\ with SHA-256 checksums and optional Authenticode signing.
param(
    [string]$Version = "0.1.0",
    [switch]$SkipSmokeTest,
    [string]$SignCertThumbprint = "",
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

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

if (-not $SkipSmokeTest) {
    & (Join-Path $PSScriptRoot "smoke-test-release.ps1")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$releaseOut = Join-Path $PSScriptRoot "ui-windows\VialNewUi.WinUi\bin\x64\Release\net8.0-windows10.0.19041.0\win-x64"
if (-not (Test-Path (Join-Path $releaseOut "Vessil.exe"))) {
    Write-Host "Could not find Release output at $releaseOut" -ForegroundColor Red
    exit 1
}

$distRoot = Join-Path $PSScriptRoot "dist"
$packageName = "Vessil-v$Version-win-x64-portable"
$stageDir = Join-Path $distRoot $packageName
$zipPath = Join-Path $distRoot "$packageName.zip"
$sumsPath = Join-Path $distRoot "SHA256SUMS.txt"

if (Test-Path $stageDir) {
    Remove-Item -Path $stageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

Write-Host "==> Staging Release files into $stageDir..." -ForegroundColor Cyan
Get-ChildItem -Path $releaseOut | Where-Object { $_.Extension -ne ".pdb" } | ForEach-Object {
    Copy-Item -Path $_.FullName -Destination $stageDir -Recurse -Force
}

$readmeSrc = Join-Path $PSScriptRoot "README.md"
if (Test-Path $readmeSrc) {
    Copy-Item -Path $readmeSrc -Destination (Join-Path $stageDir "README.md") -Force
}

$licenseSrc = Join-Path $PSScriptRoot "LICENSE"
if (Test-Path $licenseSrc) {
    Copy-Item -Path $licenseSrc -Destination (Join-Path $stageDir "LICENSE") -Force
}

$portableNote = @"
Vessil Portable Mode is enabled by this file (portable.txt).
While portable.txt sits next to Vessil.exe, settings.json and error.log are stored
inside a local .\data\ subfolder. Delete portable.txt to use %LOCALAPPDATA%\Vessil instead.
"@
Set-Content -Path (Join-Path $stageDir "portable.txt") -Value $portableNote -Encoding UTF8

$stagedExe = Join-Path $stageDir "Vessil.exe"
$stagedDll = Join-Path $stageDir "vial_core.dll"

if (-not [string]::IsNullOrWhiteSpace($SignCertThumbprint)) {
    $signTool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if (-not $signTool) {
        $sdkBinRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
        if (Test-Path $sdkBinRoot) {
            $found = Get-ChildItem -Path $sdkBinRoot -Filter "signtool.exe" -Recurse -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match "\\x64\\" } |
                Sort-Object FullName -Descending |
                Select-Object -First 1
            if ($found) {
                $signTool = $found.FullName
            }
        }
    }
    if (-not $signTool) {
        Write-Host "signtool.exe not found; cannot sign binaries." -ForegroundColor Red
        exit 1
    }

    $signToolExe = if ($signTool -is [string]) { $signTool } else { $signTool.Source }
    Write-Host "==> Signing binaries with certificate $SignCertThumbprint..." -ForegroundColor Cyan
    & $signToolExe sign /fd SHA256 /sha1 $SignCertThumbprint /tr $TimestampUrl /td SHA256 $stagedExe $stagedDll
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
else {
    Write-Host "NOTE: Binaries are unsigned (pass -SignCertThumbprint <thumbprint> when ready to sign)." -ForegroundColor Yellow
}

if (Test-Path $zipPath) {
    Remove-Item -Path $zipPath -Force
}
Write-Host "==> Creating zip archive $zipPath..." -ForegroundColor Cyan
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $stageDir,
    $zipPath,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false)
if (-not (Test-Path $zipPath)) {
    Write-Host "Failed to create zip archive at $zipPath" -ForegroundColor Red
    exit 1
}

Write-Host "==> Writing SHA-256 checksums to $sumsPath..." -ForegroundColor Cyan
$lines = @()
foreach ($item in @(
    @{ Path = $zipPath; Label = "$packageName.zip" },
    @{ Path = $stagedExe; Label = "$packageName/Vessil.exe" },
    @{ Path = $stagedDll; Label = "$packageName/vial_core.dll" }
)) {
    if (Test-Path $item.Path) {
        $hash = (Get-FileHash -Algorithm SHA256 -Path $item.Path).Hash.ToLowerInvariant()
        $lines += "$hash  $($item.Label)"
    }
}
Set-Content -Path $sumsPath -Value $lines -Encoding ASCII

Write-Host "==> Packaged successfully!" -ForegroundColor Green
$lines | ForEach-Object { Write-Host "    $_" }
