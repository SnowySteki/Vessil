# Shared helper: locates MSVC Build Tools (link.exe) and Windows SDK when not already on PATH.
if (Get-Command link.exe -ErrorAction SilentlyContinue) {
    return
}

$msvcRoot = ""

# Prefer vswhere.exe so Community, Professional, Enterprise, and Build Tools installs are all found.
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
    $installPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
    if ($installPath) {
        $candidate = Join-Path $installPath "VC\Tools\MSVC"
        if (Test-Path $candidate) {
            $msvcRoot = $candidate
        }
    }
}

# Fallback to common standalone Build Tools paths.
if (-not $msvcRoot) {
    foreach ($path in @(
        "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC",
        "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC"
    )) {
        if (Test-Path $path) {
            $msvcRoot = $path
            break
        }
    }
}

$sdkRoot = "C:\Program Files (x86)\Windows Kits\10"
if ($msvcRoot -and (Test-Path "$sdkRoot\Include")) {
    $msvcDir = Get-ChildItem $msvcRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    $sdkVer = Get-ChildItem "$sdkRoot\Include" -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if ($msvcDir -and $sdkVer) {
        $env:PATH = "$($msvcDir.FullName)\bin\Hostx64\x64;$sdkRoot\bin\$($sdkVer.Name)\x64;$env:PATH"
        $env:INCLUDE = "$($msvcDir.FullName)\include;$sdkRoot\Include\$($sdkVer.Name)\ucrt;$sdkRoot\Include\$($sdkVer.Name)\um;$sdkRoot\Include\$($sdkVer.Name)\shared;$sdkRoot\Include\$($sdkVer.Name)\winrt"
        $env:LIB = "$($msvcDir.FullName)\lib\x64;$sdkRoot\Lib\$($sdkVer.Name)\ucrt\x64;$sdkRoot\Lib\$($sdkVer.Name)\um\x64"
    }
}
