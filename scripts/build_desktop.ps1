<#
.SYNOPSIS
    Skrip Build, Quality Gate, Packaging & Code-Signing Lokal untuk
    Trinity Live Studio — Rust Edition (Engineered by QHIRAN).

.DESCRIPTION
    Menjalankan rangkaian lengkap:
      1. Quality Gate: cargo fmt --check, cargo clippy -D warnings, cargo test --workspace
      2. Release Build: trinity-live-studio.exe, trinity-tiktok-connector.exe, trinity-sign-tool.exe
      3. Smoke test --self-check pada biner sidecar rilis
      4. (Opsional) Tanda tangan RSA-4096 manifest & Windows PE Authenticode
      5. Penyusunan paket rilis portabel Windows di dist\ + SHA256SUMS.txt + arsip .zip

.EXAMPLE
    .\scripts\build_desktop.ps1
    .\scripts\build_desktop.ps1 -SignPassword "PasswordPFXAnda"
    .\scripts\build_desktop.ps1 -SkipTests
#>

param(
    [string]$PfxPath = "certs\qhiran_codesign.pfx",
    [string]$SignPassword = "",
    [switch]$SkipTests,
    [switch]$SkipSign
)

$ErrorActionPreference = "Stop"

# Baca versi dari Cargo.toml workspace
$cargoToml = Get-Content "Cargo.toml" -Raw
$versionMatch = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
$appVersion = if ($versionMatch.Success) { $versionMatch.Groups[1].Value } else { "3.0.0" }

Write-Host "==============================================================" -ForegroundColor Cyan
Write-Host "  Trinity Live Studio v$appVersion - Pure Rust Release Builder" -ForegroundColor Cyan
Write-Host "  Engineered by Muh. Qhiran. N (QHIRAN Studio)" -ForegroundColor DarkGray
Write-Host "==============================================================" -ForegroundColor Cyan

if (-not $SkipTests) {
    Write-Host "`n=== [1/5] Quality Gate: rustfmt, clippy & cargo test ===" -ForegroundColor Cyan
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt --check gagal!" }

    cargo clippy --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "cargo clippy gagal!" }

    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "cargo test --workspace gagal!" }
} else {
    Write-Host "`n=== [1/5] Quality Gate dilewati (-SkipTests) ===" -ForegroundColor Yellow
}

Write-Host "`n=== [2/5] Kompilasi Release Binaries (LTO + Strip) ===" -ForegroundColor Cyan
cargo build --release -p iot-app -p iot-connector-bin -p iot-security --bin trinity-live-studio --bin trinity-tiktok-connector --bin trinity-sign-tool
if ($LASTEXITCODE -ne 0) { throw "Kompilasi --release gagal!" }

$appExe = "target\release\trinity-live-studio.exe"
$connExe = "target\release\trinity-tiktok-connector.exe"

if (-not (Test-Path $appExe)) { throw "Biner utama tidak ditemukan: $appExe" }
if (-not (Test-Path $connExe)) { throw "Biner sidecar tidak ditemukan: $connExe" }

Write-Host "`n=== [3/5] Smoke Test Release Sidecar Connector (--self-check) ===" -ForegroundColor Cyan
$selfCheckOut = & $connExe --self-check
if ($LASTEXITCODE -ne 0) { throw "Sidecar --self-check gagal!" }
Write-Host "  Self-check: $selfCheckOut" -ForegroundColor Green

$canSign = (-not $SkipSign) -and (Test-Path $PfxPath)
$effectivePw = if ($SignPassword) { $SignPassword } else { $env:CODESIGN_PFX_PASSWORD }

if ($canSign -and $effectivePw) {
    Write-Host "`n=== [4/5] Penandatanganan Kriptografi RSA-4096 & Authenticode ===" -ForegroundColor Cyan
    & .\scripts\sign_app.ps1 -PfxPath $PfxPath -Password $effectivePw -SignManifestOnly
    & .\scripts\sign_app.ps1 -PfxPath $PfxPath -Password $effectivePw -ExePath $appExe -SignExeOnly
    & .\scripts\sign_app.ps1 -PfxPath $PfxPath -Password $effectivePw -ExePath $connExe -SignExeOnly
} else {
    Write-Host "`n=== [4/5] Code Signing dilewati (PFX atau password tidak diberikan) ===" -ForegroundColor Yellow
}

Write-Host "`n=== [5/5] Penyusunan Paket Rilis Portabel Windows (dist\) ===" -ForegroundColor Cyan
$bundleName = "TrinityLiveStudio-v$appVersion-win64"
$bundleDir = Join-Path "dist" $bundleName
$zipPath = Join-Path "dist" "$bundleName.zip"

$runningProc = Get-Process -Name "Trinity Live Studio" -ErrorAction SilentlyContinue
if ($runningProc) {
    throw "Trinity Live Studio.exe sedang berjalan (PID: $($runningProc.Id -join ', ')). Tutup aplikasi terlebih dahulu lalu jalankan ulang skrip ini."
}

Remove-Item -Recurse -Force $bundleDir -ErrorAction SilentlyContinue
Remove-Item -Force $zipPath -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $bundleDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $bundleDir "certs") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $bundleDir "config") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $bundleDir "firmware\ArduinoTiktokLive") -Force | Out-Null

Copy-Item $appExe (Join-Path $bundleDir "Trinity Live Studio.exe") -Force
Copy-Item $connExe (Join-Path $bundleDir "trinity-tiktok-connector.exe") -Force
Copy-Item "certs\qhiran_codesign.cer" (Join-Path $bundleDir "certs\qhiran_codesign.cer") -Force
if (Test-Path "certs\author_signature.json") {
    Copy-Item "certs\author_signature.json" (Join-Path $bundleDir "certs\author_signature.json") -Force
}
if (Test-Path "config\protocol_config.json") {
    Copy-Item "config\protocol_config.json" (Join-Path $bundleDir "config\protocol_config.json") -Force
}
Copy-Item "firmware\ArduinoTiktokLive\*.ino" (Join-Path $bundleDir "firmware\ArduinoTiktokLive\") -Force
if (Test-Path "docs\client\Trinity_Live_Studio_User_Guide.docx") {
    Copy-Item "docs\client\Trinity_Live_Studio_User_Guide.docx" (Join-Path $bundleDir "Trinity_Live_Studio_User_Guide.docx") -Force
}
foreach ($legal in @("LICENSE", "NOTICE")) {
    if (Test-Path $legal) {
        Copy-Item $legal (Join-Path $bundleDir $legal) -Force
    }
}

# Hitung SHA256SUMS.txt
$hashLines = @()
foreach ($rel in @("Trinity Live Studio.exe", "trinity-tiktok-connector.exe", "certs\qhiran_codesign.cer", "config\protocol_config.json")) {
    $full = Join-Path $bundleDir $rel
    if (Test-Path $full) {
        $h = (Get-FileHash -Path $full -Algorithm SHA256).Hash
        $hashLines += "$h  $rel"
    }
}
[System.IO.File]::WriteAllLines((Join-Path $bundleDir "SHA256SUMS.txt"), $hashLines, [System.Text.Encoding]::ASCII)

Compress-Archive -Path "$bundleDir\*" -DestinationPath $zipPath -CompressionLevel Optimal -Force

$appInfo = Get-Item (Join-Path $bundleDir "Trinity Live Studio.exe")
$connInfo = Get-Item (Join-Path $bundleDir "trinity-tiktok-connector.exe")
$zipInfo = Get-Item $zipPath

Write-Host "`n=================== BUILD RILIS BERHASIL ===================" -ForegroundColor Green
Write-Host "Folder Rilis  : $(Resolve-Path $bundleDir)"
Write-Host "Arsip ZIP     : $(Resolve-Path $zipPath) ($([math]::Round($zipInfo.Length / 1MB, 2)) MB)"
Write-Host "Aplikasi GUI  : $([math]::Round($appInfo.Length / 1MB, 2)) MB"
Write-Host "Sidecar Conn  : $([math]::Round($connInfo.Length / 1MB, 2)) MB"
Write-Host "ProductName   : $($appInfo.VersionInfo.ProductName)"
Write-Host "CompanyName   : $($appInfo.VersionInfo.CompanyName)"
Write-Host "Version       : $($appInfo.VersionInfo.ProductVersion)"
Write-Host "Copyright     : $($appInfo.VersionInfo.LegalCopyright)"
Write-Host "============================================================" -ForegroundColor Green
