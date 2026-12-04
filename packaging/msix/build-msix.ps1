# Builds an MSIX package for the Microsoft Store (or for sideloading when signed).
#
# Prerequisites: Windows 10/11 SDK (provides makeappx.exe and signtool.exe),
# the release build from `cargo build --release -p vexlore`.
#
# Usage:
#   ./packaging/msix/build-msix.ps1 -Version 0.1.0
#   ./packaging/msix/build-msix.ps1 -Version 0.1.0 -PfxPath cert.pfx -PfxPassword '...'   # sideload test

param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$PfxPath,
    [string]$PfxPassword
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$dist = Join-Path $root "dist"
$staging = Join-Path $dist "msix-staging"
$exe = Join-Path $root "target\release\vexlore.exe"
if (-not (Test-Path $exe)) { throw "Release binary not found. Run: cargo build --release -p vexlore" }

# Locate the newest Windows SDK tools.
$sdkBin = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { $_.Name -match '^\d+\.' } |
    Sort-Object Name -Descending | Select-Object -First 1
$makeappx = Join-Path $sdkBin.FullName "x64\makeappx.exe"
$signtool = Join-Path $sdkBin.FullName "x64\signtool.exe"

# Stage the package contents.
Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path (Join-Path $staging "Assets") | Out-Null
Copy-Item $exe $staging
Copy-Item (Join-Path $root "LICENSE") $staging
Copy-Item (Join-Path $root "THIRD_PARTY_NOTICES.md") $staging
Copy-Item (Join-Path $PSScriptRoot "Assets\*") (Join-Path $staging "Assets")

# Stamp the release version into the manifest. MSIX needs four numeric parts.
$parts = @($Version.Split('.') + @('0', '0', '0', '0'))[0..3] -join '.'
$manifest = Get-Content (Join-Path $PSScriptRoot "AppxManifest.xml") -Raw
$manifest = $manifest -replace 'Version="[^"]*"', "Version=`"$parts`""
Set-Content -Path (Join-Path $staging "AppxManifest.xml") -Value $manifest -Encoding UTF8

$output = Join-Path $dist "Vexlore-$Version-x64.msix"
& $makeappx pack /d $staging /p $output /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }

if ($PfxPath) {
    # Self-signed sideload test only. Store submissions are signed by Microsoft
    # and must NOT be signed here.
    & $signtool sign /fd SHA256 /a /f $PfxPath /p $PfxPassword $output
    if ($LASTEXITCODE -ne 0) { throw "signtool failed" }
}

Write-Host "MSIX written to $output"
Write-Host "Upload this file to Partner Center (Store) or keep it for sideload testing."
