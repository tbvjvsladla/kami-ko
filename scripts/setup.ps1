# Run in Windows PowerShell 5.1+ or PowerShell 7. No global profile/PATH edits.
[CmdletBinding()]
param([string]$NativeBin = "C:\msys64\ucrt64\bin")
$ErrorActionPreference = "Stop"
if ([Environment]::OSVersion.Platform -ne "Win32NT" -or
    [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne "X64") {
    throw "Supported setup target: Windows x64."
}
$KamiPackage = Split-Path -Parent $PSScriptRoot
foreach ($Tool in @("cargo", "uv")) { Get-Command $Tool -ErrorAction Stop | Out-Null }
foreach ($Tool in @("rsvg-convert.exe", "fc-match.exe")) {
    if (-not (Test-Path (Join-Path $NativeBin $Tool))) { throw "Missing $Tool in $NativeBin. Read references/installation.md." }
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
    $env:UV_PYTHON_PREFERENCE = "only-managed"
    $env:PYTHONUTF8 = "1"
    $env:PYTHONDONTWRITEBYTECODE = "1"
    $env:KAMI_NATIVE_BIN = $NativeBin
    $env:WEASYPRINT_DLL_DIRECTORIES = $NativeBin
    $env:PUPPETEER_CACHE_DIR = Join-Path $KamiPackage "runtime\browser-cache"
    New-Item -ItemType Directory -Force "runtime\downloads" | Out-Null
    if (-not (Test-Path "runtime\node\node.exe")) {
        if (Test-Path "runtime\node") { throw "Incomplete runtime/node exists. Inspect and move it aside before retry." }
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/v24.15.0/node-v24.15.0-win-x64.zip" -OutFile "runtime\downloads\node-v24.15.0-win-x64.zip"
        Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/v24.15.0/SHASUMS256.txt" -OutFile "runtime\downloads\SHASUMS256.txt"
        $HashLine = @(Get-Content "runtime\downloads\SHASUMS256.txt" | Where-Object { $_ -match "  node-v24.15.0-win-x64.zip$" })
        if ($HashLine.Count -ne 1) { throw "Node checksum entry is missing or ambiguous." }
        $Expected = ($HashLine[0] -split "\s+")[0]
        $Actual = (Get-FileHash "runtime\downloads\node-v24.15.0-win-x64.zip" -Algorithm SHA256).Hash
        if ($Actual -ne $Expected) { throw "Node SHA-256 mismatch." }
        Expand-Archive "runtime\downloads\node-v24.15.0-win-x64.zip" "runtime\downloads\node-unpacked" -Force
        Move-Item "runtime\downloads\node-unpacked\node-v24.15.0-win-x64" "runtime\node"
    }
    $Node = Join-Path $KamiPackage "runtime\node\node.exe"
    if ((& $Node --version) -ne "v24.15.0") { throw "Expected Node v24.15.0" }
    $env:PATH = "$(Join-Path $KamiPackage 'runtime\node');$NativeBin;$env:PATH"
    Invoke-Checked uv @("sync", "--project", "runtime", "--locked", "--python", "3.12")
    $env:PUPPETEER_SKIP_DOWNLOAD = "true"
    Invoke-Checked $Node @("runtime/node/node_modules/npm/bin/npm-cli.js", "ci", "--prefix", "runtime", "--cache", "runtime/npm-cache")
    Remove-Item Env:PUPPETEER_SKIP_DOWNLOAD
    Invoke-Checked $Node @("runtime/node_modules/puppeteer/install.mjs")
    Invoke-Checked cargo @("build", "--release", "--locked", "--manifest-path", "Cargo.toml")
    Invoke-Checked "target\release\kami-ko.exe" @("doctor")
    Write-Host "Setup complete. Keep KAMI_NATIVE_BIN and WEASYPRINT_DLL_DIRECTORIES set in each calling process."
} finally { Pop-Location }
