# Builds the MSI installer with the WiX Toolset v5 (`wix` .NET tool).
#
# Prerequisites:
#   dotnet tool install --global wix --version 5.0.2
#   cargo build --release -p vexlore
#
# Usage:
#   ./packaging/wix/build-msi.ps1 -Version 0.1.0

param(
    [Parameter(Mandatory = $true)][string]$Version
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$exe = Join-Path $root "target\release\vexlore.exe"
$icon = Join-Path $root "crates\app\assets\icon.ico"
$license = Join-Path $root "LICENSE"
$notice = Join-Path $root "THIRD_PARTY_NOTICES.md"
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

if (-not (Test-Path $exe)) { throw "Release binary not found. Run: cargo build --release -p vexlore" }

# WiX requires a plain x.y.z version for the MSI ProductVersion.
$msiVersion = ($Version -split '[.+-]')[0..2] -join '.'
$output = Join-Path $dist "Vexlore-$Version-x64.msi"

wix build (Join-Path $PSScriptRoot "main.wxs") `
    -arch x64 `
    -d "Version=$msiVersion" `
    -d "ExePath=$exe" `
    -d "IconPath=$icon" `
    -d "LicensePath=$license" `
    -d "NoticePath=$notice" `
    -o $output
if ($LASTEXITCODE -ne 0) { throw "wix build failed" }

Write-Host "MSI written to $output"
