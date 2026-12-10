# Run in Windows PowerShell 5.1+ or PowerShell 7. No global profile/PATH edits.
[CmdletBinding()]
param([string]$NativeBin = "C:\msys64\ucrt64\bin")
$ErrorActionPreference = "Stop"
if ([Environment]::OSVersion.Platform -ne "Win32NT" -or
    [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne "X64") {
    throw "Supported setup target: Windows x64."
}
$KamiPackage = Split-Path -Parent $PSScriptRoot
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
        throw "Missing node in PATH. Install Node.js 20+ or set KAMI_NODE. Read references/installation.md."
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
foreach ($Tool in @("cargo", "uv")) {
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
    Invoke-Checked uv @("sync", "--project", "runtime")
    $env:PUPPETEER_SKIP_DOWNLOAD = "true"
    Invoke-Checked $NpmBin @("install", "--prefix", "runtime", "--cache", "runtime/npm-cache")
    Remove-Item Env:PUPPETEER_SKIP_DOWNLOAD
    try {
        Invoke-Checked $NodeBin @("runtime/node_modules/puppeteer/install.mjs")
    } catch {
        throw "Puppeteer browser install failed. Inspect runtime\browser-cache, move any incomplete cache aside, then rerun scripts/setup.ps1. See references/installation.md. ($($_.Exception.Message))"
    }
    Invoke-Checked cargo @("build", "--release", "--manifest-path", "Cargo.toml")
    Invoke-Checked "target\release\kami-ko.exe" @("doctor")
    Write-Host "Setup complete. Keep KAMI_NATIVE_BIN and WEASYPRINT_DLL_DIRECTORIES set in each calling process."
} finally { Pop-Location }
