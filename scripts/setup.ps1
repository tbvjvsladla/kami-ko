# Run in Windows PowerShell 5.1+ or PowerShell 7. No global profile/PATH edits.
[CmdletBinding()]
param([string]$NativeBin = "C:\msys64\ucrt64\bin")
$ErrorActionPreference = "Stop"
if ([Environment]::OSVersion.Platform -ne "Win32NT" -or
    [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne "X64") {
    throw "Supported setup target: Windows x64."
}
$KamiPackage = Split-Path -Parent $PSScriptRoot
$Saved = @{}
foreach ($Key in @("PATH", "KAMI_NODE", "KAMI_NATIVE_BIN", "KAMI_RUNTIME_ROOT",
        "WEASYPRINT_DLL_DIRECTORIES", "UV_CACHE_DIR", "UV_PYTHON_INSTALL_DIR",
        "UV_PROJECT_ENVIRONMENT", "UV_PYTHON_PREFERENCE", "CARGO_TARGET_DIR",
        "PYTHONUTF8", "PYTHONDONTWRITEBYTECODE", "PUPPETEER_CACHE_DIR", "PUPPETEER_SKIP_DOWNLOAD")) {
    $Saved[$Key] = [Environment]::GetEnvironmentVariable($Key)
}
try {
    $NodeBin = $null
    $NodeDir = $null
    if (-not [string]::IsNullOrWhiteSpace($env:KAMI_NODE)) {
        $RawNode = $env:KAMI_NODE.Trim()
        if (Test-Path -LiteralPath $RawNode -PathType Leaf) {
            $NodeBin = (Resolve-Path -LiteralPath $RawNode).Path
        } elseif (-not $RawNode.Contains("\") -and -not $RawNode.Contains("/")) {
            $NodeCmd = Get-Command $RawNode -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($NodeCmd -and $NodeCmd.Source -and (Test-Path -LiteralPath $NodeCmd.Source -PathType Leaf)) {
                $NodeBin = $NodeCmd.Source
            }
        }
        if (-not $NodeBin) {
            throw "KAMI_NODE path is not an executable node: $RawNode. Read references/installation.md."
        }
        $env:KAMI_NODE = $NodeBin
        $NodeDir = Split-Path -Parent $NodeBin
        if ($NodeDir) { $env:PATH = "$NodeDir;$env:PATH" }
    } else {
        $NodeCmd = Get-Command "node" -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($NodeCmd -and $NodeCmd.Source -and (Test-Path -LiteralPath $NodeCmd.Source -PathType Leaf)) {
            $NodeBin = $NodeCmd.Source
            $NodeDir = Split-Path -Parent $NodeBin
        } else {
            throw "Missing node in PATH. Install Node.js 20 or 22+ or set KAMI_NODE. Read references/installation.md."
        }
    }
    $NpmBin = $null
    if ($NodeDir) {
        foreach ($CandidateName in @("npm.cmd", "npm.exe", "npm")) {
            $CandidatePath = Join-Path $NodeDir $CandidateName
            if (Test-Path -LiteralPath $CandidatePath -PathType Leaf) {
                $NpmBin = $CandidatePath
                break
            }
        }
    }
    if (-not $NpmBin) {
        $NpmCmd = Get-Command "npm" -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $NpmCmd) {
            throw "Missing npm in PATH. Read references/installation.md."
        }
        $NpmBin = if ($NpmCmd.Source) { $NpmCmd.Source } else { $NpmCmd.Definition }
    }
    foreach ($Tool in @("cargo", "rustc", "uv")) {
        if (-not (Get-Command $Tool -ErrorAction SilentlyContinue)) {
            if ($Tool -eq "cargo" -and (Test-Path (Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"))) {
                throw "Missing cargo in PATH, though $env:USERPROFILE\.cargo\bin\cargo.exe exists. Add it to the current session PATH and retry. Read references/installation.md."
            }
            throw "Missing $Tool in PATH. Read references/installation.md."
        }
    }
    foreach ($Tool in @("rsvg-convert.exe", "fc-match.exe")) {
        if (-not (Test-Path (Join-Path $NativeBin $Tool))) { throw "Missing $Tool in $NativeBin. Read references/installation.md." }
    }
    $NodeVersionRaw = & $NodeBin --version
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to run $NodeBin --version (exit code $LASTEXITCODE)."
    }
    $NodeVersion = ($NodeVersionRaw | Out-String).Trim()
    $NodeMajor = 0
    if (-not ($NodeVersion -match '^v?(\d+)\.') -or -not [int]::TryParse($Matches[1], [ref]$NodeMajor) -or $NodeMajor -lt 20 -or $NodeMajor -eq 21) {
        throw "Unsupported Node.js version: $NodeVersion. Install Node.js 20 LTS or 22+ (Puppeteer 25.x recommends 22.12+)."
    }
    $RustVersion = & rustc --version
    if ($LASTEXITCODE -ne 0 -or $RustVersion -notmatch '^rustc (\d+\.\d+\.\d+)' -or [version]$Matches[1] -lt [version]'1.85.0') {
        throw "Unsupported rustc: $RustVersion. Install Rust 1.85+ and check PATH."
    }
    function Invoke-Checked {
        param([string]$Program, [string[]]$Arguments)
        & $Program @Arguments
        if ($LASTEXITCODE -ne 0) { throw "$Program exited with code $LASTEXITCODE" }
    }
    Push-Location $KamiPackage
    try {
        $env:CARGO_TARGET_DIR = Join-Path $KamiPackage "target"
        $env:UV_CACHE_DIR = Join-Path $KamiPackage "runtime\uv-cache"
        $env:UV_PYTHON_INSTALL_DIR = Join-Path $KamiPackage "runtime\python"
        $env:UV_PYTHON_PREFERENCE = "managed"
        $env:PYTHONUTF8 = "1"
        $env:PYTHONDONTWRITEBYTECODE = "1"
        $env:KAMI_NATIVE_BIN = $NativeBin
        $env:WEASYPRINT_DLL_DIRECTORIES = $NativeBin
        $env:PUPPETEER_CACHE_DIR = Join-Path $KamiPackage "runtime\browser-cache"
        $env:PATH = if ($NodeDir) { "$NodeDir;$NativeBin;$env:PATH" } else { "$NativeBin;$env:PATH" }
        $env:UV_PROJECT_ENVIRONMENT = Join-Path $KamiPackage "runtime\.venv"
        Invoke-Checked uv @("sync", "--project", "runtime")
        $env:PUPPETEER_SKIP_DOWNLOAD = "true"
        try {
            Invoke-Checked $NpmBin @("install", "--prefix", "runtime", "--cache", "runtime/npm-cache")
        } catch {
            throw "npm install failed. Check network and runtime/npm-cache, then rerun scripts/setup.ps1. ($($_.Exception.Message))"
        }
        $env:PUPPETEER_SKIP_DOWNLOAD = $null
        try {
            Invoke-Checked $NodeBin @("runtime/node_modules/puppeteer/install.mjs")
        } catch {
            throw "Puppeteer browser install failed. Inspect runtime\browser-cache, move any incomplete cache aside, then rerun scripts/setup.ps1. See references/installation.md. ($($_.Exception.Message))"
        }
        $env:KAMI_RUNTIME_ROOT = Join-Path $KamiPackage "runtime"
        try {
            Invoke-Checked $NodeBin @("scripts/runtime_probe.mjs")
        } catch {
            throw "Check Node modules and Puppeteer runtime/browser-cache. Move incomplete cache aside and rerun scripts/setup.ps1. ($($_.Exception.Message))"
        }
        Invoke-Checked cargo @("build", "--release", "--manifest-path", "Cargo.toml")
        try {
            $Doctor = Invoke-Checked "target\release\kami-ko.exe" @("--root", $KamiPackage, "doctor")
            $Doctor
            $Font = ($Doctor -join "`n" | ConvertFrom-Json).native.fontconfig
            if ($Font -notmatch 'Pretendard') {
                throw "Expected Pretendard, got '$Font'. Check assets/fonts and runtime/cache/fonts.conf."
            }
        } catch {
            throw "doctor failed. Check UCRT64 NativeBin, fonts and browser-cache, then rerun scripts/setup.ps1. ($($_.Exception.Message))"
        }
        Write-Host "Setup complete. Keep KAMI_NATIVE_BIN and WEASYPRINT_DLL_DIRECTORIES set in each calling process."
    } finally { Pop-Location }
} finally {
    foreach ($Key in $Saved.Keys) {
        [Environment]::SetEnvironmentVariable($Key, $Saved[$Key], "Process")
    }
}
