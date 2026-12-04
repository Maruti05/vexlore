# Creates a portable ZIP: unzip and run, no installation, settings stay in %APPDATA%.
#
# Usage:
#   ./scripts/package-portable.ps1 -Version 0.1.0

param(
    [Parameter(Mandatory = $true)][string]$Version
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "target\release\vexlore.exe"
$dist = Join-Path $root "dist"
$staging = Join-Path $dist "portable"
if (-not (Test-Path $exe)) { throw "Release binary not found. Run: cargo build --release -p vexlore" }

Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $staging | Out-Null
Copy-Item $exe $staging
Copy-Item (Join-Path $root "LICENSE") $staging
Copy-Item (Join-Path $root "THIRD_PARTY_NOTICES.md") $staging
Copy-Item (Join-Path $root "README.md") $staging

$zip = Join-Path $dist "Vexlore-$Version-x64-portable.zip"
Compress-Archive -Path (Join-Path $staging "*") -DestinationPath $zip -Force
Write-Host "Portable ZIP written to $zip"
