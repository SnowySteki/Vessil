# Packages a truly standalone (self-contained .NET 8 + Windows App SDK) Windows x64 Release
# into dist\ with SHA-256 checksums and optional Authenticode signing.
param(
    [string]$Version = "0.1.0",
    [switch]$SkipSmokeTest,
    [switch]$NoRestore,
    [string]$SignCertThumbprint = "",
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"

Push-Location $PSScriptRoot
try {
    . (Join-Path $PSScriptRoot "scripts\init-msvc.ps1")

    Write-Host "==> Building Release Rust core DLL (vial-ffi)..." -ForegroundColor Cyan
    cargo build --release -p vial-ffi
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $proj = "ui-windows\VialNewUi.WinUi\VialNewUi.WinUi.csproj"
    $publishOut = Join-Path $PSScriptRoot "ui-windows\VialNewUi.WinUi\bin\x64\Release\publish-win-x64"
    if (Test-Path $publishOut) {
        Remove-Item -Path $publishOut -Recurse -Force
    }

    Write-Host "==> Publishing self-contained Release WinUI 3 app (.NET 8 bundled)..." -ForegroundColor Cyan
    $publishArgs = @(
        "publish", $proj,
        "-c", "Release",
        "-p:Platform=x64",
        "-r", "win-x64",
        "--self-contained", "true",
        "-p:Version=$Version",
        "-o", $publishOut
    )
    if ($NoRestore) {
        $publishArgs += "--no-restore"
    }
    dotnet @publishArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    if (-not (Test-Path (Join-Path $publishOut "Vessil.exe"))) {
        Write-Host "Could not find published Vessil.exe at $publishOut" -ForegroundColor Red
        exit 1
    }
    if (-not (Test-Path (Join-Path $publishOut "coreclr.dll"))) {
        Write-Host "Self-contained publish is missing coreclr.dll at $publishOut" -ForegroundColor Red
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

    Write-Host "==> Staging standalone Release files into $stageDir..." -ForegroundColor Cyan
    Copy-Item -Path (Join-Path $publishOut "*") -Destination $stageDir -Recurse -Force
    # Exclude any debug symbol files recursively so the portable ZIP stays lean.
    Get-ChildItem -Path $stageDir -Filter "*.pdb" -Recurse -File | Remove-Item -Force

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
    $stagedAppDll = Join-Path $stageDir "Vessil.dll"
    $stagedCoreDll = Join-Path $stageDir "vial_core.dll"

    if (-not $SkipSmokeTest) {
        # Smoke-test the exact staged standalone binary without rebuilding Release a second time.
        & (Join-Path $PSScriptRoot "smoke-test-release.ps1") -SkipBuild -ExePath $stagedExe
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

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
        & $signToolExe sign /fd SHA256 /sha1 $SignCertThumbprint /tr $TimestampUrl /td SHA256 $stagedExe $stagedAppDll $stagedCoreDll
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    else {
        Write-Host "NOTE: Binaries are unsigned (pass -SignCertThumbprint <thumbprint> when ready to sign)." -ForegroundColor Yellow
    }

    if (Test-Path $zipPath) {
        Remove-Item -Path $zipPath -Force
    }
    Write-Host "==> Creating zip archive $zipPath (with single root folder)..." -ForegroundColor Cyan
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $stageDir,
        $zipPath,
        [System.IO.Compression.CompressionLevel]::Optimal,
        $true)
    if (-not (Test-Path $zipPath)) {
        Write-Host "Failed to create zip archive at $zipPath" -ForegroundColor Red
        exit 1
    }

    Write-Host "==> Writing SHA-256 checksums to $sumsPath..." -ForegroundColor Cyan
    $lines = @()
    foreach ($item in @(
        @{ Path = $zipPath; Label = "$packageName.zip" },
        @{ Path = $stagedExe; Label = "$packageName/Vessil.exe" },
        @{ Path = $stagedAppDll; Label = "$packageName/Vessil.dll" },
        @{ Path = $stagedCoreDll; Label = "$packageName/vial_core.dll" }
    )) {
        if (Test-Path $item.Path) {
            $hash = (Get-FileHash -Algorithm SHA256 -Path $item.Path).Hash.ToLowerInvariant()
            $lines += "$hash  $($item.Label)"
        }
    }
    Set-Content -Path $sumsPath -Value $lines -Encoding ASCII

    $zipSizeMb = [Math]::Round(((Get-Item $zipPath).Length / 1MB), 1)
    Write-Host "==> Packaged successfully! ($zipSizeMb MB)" -ForegroundColor Green
    $lines | ForEach-Object { Write-Host "    $_" }
}
finally {
    Pop-Location
}
