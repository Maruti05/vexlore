# Publishing Guide

How to get Vexlore into the Microsoft Store and the other channels. Work through the
checklist once; releases after that are mostly re-running the scripts.

## Before any release

- [ ] `cargo test --workspace`, `cargo clippy`, `cargo fmt --check` all pass.
- [ ] Manual checklist in [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md#testing-strategy) done.
- [ ] Version bumped in `Cargo.toml` (`workspace.package.version`) and `CHANGELOG.md`.
- [ ] `PRIVACY.md` still matches the app's behaviour.
- [ ] Git tag `vX.Y.Z` pushed (this starts `.github/workflows/release.yml`).

## Name and trademark

Vexlore was chosen because searches found no existing software product with that name.
Searches are not legal clearance. Before you spend money on a launch:

1. Search the USPTO (or your national register) and EUIPO for the word and for classes 9 and 42.
2. Search app stores (Microsoft Store, winget, Scoop, Google Play, Apple App Store).
3. Check the domain and social handles you want.
4. If you need certainty, ask a trademark attorney.

## Microsoft Store

### 1. Developer account

1. Create a [Partner Center](https://partner.microsoft.com/dashboard) account. An individual
   or company account works; the one-time fee differs by region and account type.
2. Complete identity verification.

### 2. Reserve the name

1. In Partner Center: **Apps and games > New product > MSIX or PWA app**.
2. Enter **Vexlore** (or the name you finally choose). Reservation is first-come-first-served.
3. Open **Product management > Product identity** and copy:
   - Package/Identity/Name
   - Package/Identity/Publisher
   - Package/Properties/PublisherDisplayName

### 3. Put the identity into the manifest

Edit `packaging/msix/AppxManifest.xml` and replace the three placeholders:

| Placeholder | Replace with |
|-------------|--------------|
| `REPLACE-PACKAGE-IDENTITY-NAME` | Package/Identity/Name |
| `REPLACE-PUBLISHER-CN` | Package/Identity/Publisher (the `CN=...` string) |
| `REPLACE-PUBLISHER-DISPLAY-NAME` | PublisherDisplayName |

### 4. Build the package

```powershell
cargo build --release -p vexlore
./packaging/msix/build-msix.ps1 -Version 0.1.0
```

Output: `dist\Vexlore-0.1.0-x64.msix`. Store packages are **not** signed by you; Microsoft
signs them after submission. Do not sign the Store upload.

Optional: to test the package on your machine before submitting, sign a copy with a
self-signed certificate and install it:

```powershell
# create a test certificate once (subject must match Publisher in the manifest)
New-SelfSignedCertificate -Type Custom -Subject "CN=REPLACE-PUBLISHER-CN" -KeyUsage DigitalSignature `
  -FriendlyName "Vexlore test" -CertStoreLocation "Cert:\CurrentUser\My" `
  -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
./packaging/msix/build-msix.ps1 -Version 0.1.0 -PfxPath test.pfx -PfxPassword "..."
```

Export the test certificate as PFX first (keep it out of git; `.pfx` is in `.gitignore`).
Install the test certificate into **Trusted People** before you double-click the `.msix`.

### 5. Store listing

Use [store/LISTING.md](store/LISTING.md) for the descriptions, keywords, age rating notes,
and the privacy statement. Upload the screenshots (at least 1 at 1366×768 or larger) and
the logos from `packaging/msix/Assets/`.

### 6. Certification notes (important)

Desktop apps that use `runFullTrust` are reviewed more closely. In **Notes for certification**, say:

- The app is a standalone file explorer for the user's own files.
- It does not require administrator rights and does not install services or drivers.
- It opens files with the default app through `explorer.exe`, and opens a terminal in the
  current folder. These are user-initiated.
- It does not collect or transmit data (see PRIVACY.md).

### 7. Submit

Choose the package, set the market and pricing (free), and submit. Certification is usually
within a few days. Rejections come with a reason; fix, re-upload, and resubmit.

## MSI installer (direct download)

```powershell
dotnet tool install --global wix --version 5.0.2
cargo build --release -p vexlore
./packaging/wix/build-msi.ps1 -Version 0.1.0
```

Before publishing:

1. Replace the `UpgradeCode` GUID in `packaging/wix/main.wxs` with a GUID you generate once
   (`[guid]::NewGuid()`). Never change it after the first release.
2. Sign the MSI and EXE with an Authenticode certificate (see Signing below).
3. The WiX XML targets WiX v5 syntax. If you update WiX, run `wix build` and fix any schema warnings.

## Portable ZIP

```powershell
./scripts/package-portable.ps1 -Version 0.1.0
```

The ZIP contains `vexlore.exe`, `LICENSE`, `THIRD_PARTY_NOTICES.md` and `README.md`. Settings
still go to `%APPDATA%`.
A "portable mode" (settings beside the exe) is on the roadmap (PRD PF-12).

## winget

1. Publish a GitHub release with the portable ZIP (the release workflow does this).
2. Compute the hash: `Get-FileHash dist\Vexlore-0.1.0-x64-portable.zip -Algorithm SHA256`.
3. Edit `packaging/winget/*.yaml`: replace `YourPublisher`, the URL, and the hash.
4. Validate: `winget validate --manifest packaging\winget`.
5. Test: `winget install --manifest packaging\winget` (on a machine where it is not installed).
6. Submit a pull request to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs),
   or use [wingetcreate](https://github.com/microsoft/winget-create) to generate the files.

## Scoop

1. Edit `packaging/scoop/vexlore.json` (URL and hash, as above).
2. Create a bucket repository (for example, `your-org/scoop-bucket`) and put the file in `bucket/`.
3. Users install with: `scoop bucket add your-org https://github.com/your-org/scoop-bucket` then
   `scoop install vexlore`.
4. `checkver` and `autoupdate` in the manifest let Scoop's bot update it on each release.

## Signing

Unsigned binaries trigger SmartScreen warnings for direct downloads. The Store does not
need your signature.

- **Certificate**: buy an OV or EV code-signing certificate, or use Azure Trusted Signing.
  EV certificates build reputation fastest.
- **Local**: `./scripts/sign.ps1 -PfxBase64 ... -PfxPassword ...` signs everything in `dist\`.
- **CI**: add `SIGNING_PFX_BASE64` and `SIGNING_PFX_PASSWORD` as repository secrets. The release
  workflow signs only when the secret exists.
- Sign the EXE **before** building the MSI and ZIP, so the installer contains the signed binary.

## Auto-update

Not yet implemented (PRD SY-03). Plan: a signed update manifest on GitHub Releases, checked
once per day with user consent. Until then, Store installs update through the Store, and
MSI and ZIP users download new versions manually or through winget and Scoop.

## Release checklist (summary)

1. Bump version, update CHANGELOG, tag `vX.Y.Z`, push.
2. Release workflow builds the MSI, ZIP and (optionally) signed binaries and publishes a GitHub release.
3. Update winget and Scoop manifests with the new URL and hash.
4. Build the MSIX locally (`build-msix.ps1`) and upload it to Partner Center.
5. Fill "What's new" in the Store listing from the CHANGELOG.
