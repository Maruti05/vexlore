# Signs every .exe and .msi in dist\ with an Authenticode certificate.
#
# Certificate sources, in order of preference:
#   1. A certificate in your CI secrets (base64 PFX), as used by release.yml.
#   2. An Azure Trusted Signing / EV token configured by your signing provider
#      (replace the signtool call below with the provider's dlib command).
#
# Usage:
#   ./scripts/sign.ps1 -PfxBase64 $env:SIGNING_PFX_BASE64 -PfxPassword $env:SIGNING_PFX_PASSWORD

param(
    [Parameter(Mandatory = $true)][string]$PfxBase64,
    [Parameter(Mandatory = $true)][string]$PfxPassword,
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root "dist"
$pfx = Join-Path $env:RUNNER_TEMP "signing.pfx"
[IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($PfxBase64))

$sdkBin = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { $_.Name -match '^\d+\.' } | Sort-Object Name -Descending | Select-Object -First 1
$signtool = Join-Path $sdkBin.FullName "x64\signtool.exe"

$files = Get-ChildItem $dist -Include *.exe, *.msi -Recurse -File
foreach ($file in $files) {
    & $signtool sign /fd SHA256 /f $pfx /p $PfxPassword /tr $TimestampUrl /td SHA256 $file.FullName
    if ($LASTEXITCODE -ne 0) { throw "Signing failed for $($file.Name)" }
}
Remove-Item $pfx -Force
Write-Host "Signed $($files.Count) file(s)."
