<#
.SYNOPSIS
    Menandatangani Manifest Kriptografi Internal (RSA-4096 + SHA-256),
    Artefak Sidecar Updater (ADR-003), dan/atau File Executable Windows (.exe)
    menggunakan Windows Authenticode SHA-256 — 100% Pure Rust + .NET (Nol Python).

.DESCRIPTION
    Mendukung tiga mode operasi:
      1. -SignManifestOnly : Menandatangani certs\author_signature.json menggunakan trinity-sign-tool.exe
      2. -SignExeOnly      : Menandatangani executable Windows (.exe) dengan Authenticode SHA-256 + RFC 3161
      3. -SignFileToB64    : Menandatangani berkas biner/JSON arbitrary (sidecar/protocol_config) dengan RSA-4096
                             dan mengeluarkan Base64 signature untuk Zero-Touch Updater (ADR-003)
      4. (Default)         : Menjalankan SignManifest + SignExe secara berurutan.

.EXAMPLE
    .\scripts\sign_app.ps1 -PfxPath "certs\qhiran_codesign.pfx" -Password "PasswordAnda"
    .\scripts\sign_app.ps1 -PfxPath "certs\qhiran_codesign.pfx" -Password "PasswordAnda" -SignFileToB64 "target\release\trinity-tiktok-connector.exe" -OutSigFile "connector.sig.b64"
#>

param(
    [string]$PfxPath = "certs\qhiran_codesign.pfx",
    [string]$CerPath = "certs\qhiran_codesign.cer",
    [string]$ManifestPath = "certs\author_signature.json",
    [string]$ExePath = "target\release\trinity-live-studio.exe",
    [string]$SignToolPath = "",
    [string]$Password = "",
    [string]$TimestampServer = "http://timestamp.digicert.com",
    [string]$SignFileToB64 = "",
    [string]$OutSigFile = "",
    [switch]$SignManifestOnly,
    [switch]$SignExeOnly,
    [switch]$SkipTimestamp
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $PfxPath)) {
    throw "File sertifikat PFX tidak ditemukan: $PfxPath. Jalankan .\scripts\create_codesign_cert.ps1 terlebih dahulu."
}

if (-not $Password) {
    if ($env:CODESIGN_PFX_PASSWORD) {
        $Password = $env:CODESIGN_PFX_PASSWORD
    } else {
        $sec = Read-Host "Masukkan password sertifikat PFX ($PfxPath)" -AsSecureString
        $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec)
        try {
            $Password = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr)
        } finally {
            [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        }
    }
}

$resolvedPfx = (Resolve-Path $PfxPath).Path
$flags = [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::Exportable -bor `
         [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::PersistKeySet
$cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($resolvedPfx, $Password, $flags)

if (-not $cert.HasPrivateKey) {
    throw "Sertifikat PFX tidak memiliki Private Key."
}

$rsaKey = [System.Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($cert)
if ($null -eq $rsaKey) {
    throw "Gagal membaca kunci privat RSA dari sertifikat PFX."
}

# Pastikan public .cer sinkron dengan PFX aktif
$cerDir = Split-Path -Parent $CerPath
if ($cerDir) {
    New-Item -ItemType Directory -Path $cerDir -Force | Out-Null
}
$cerBytes = $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
$resolvedCerOut = if ([System.IO.Path]::IsPathRooted($CerPath)) { $CerPath } else { Join-Path (Get-Location) $CerPath }
[System.IO.File]::WriteAllBytes($resolvedCerOut, $cerBytes)

# ==========================================================
# MODE KHUSUS: TANDA TANGAN FILE ARBITRARY -> BASE64 (ADR-003)
# ==========================================================
if ($SignFileToB64) {
    if (-not (Test-Path $SignFileToB64)) {
        throw "Berkas target untuk ditandatangani tidak ditemukan: $SignFileToB64"
    }
    $rawBytes = [System.IO.File]::ReadAllBytes((Resolve-Path $SignFileToB64).Path)
    $sigBytes = $rsaKey.SignData(
        $rawBytes,
        [System.Security.Cryptography.HashAlgorithmName]::SHA256,
        [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
    )
    $sigB64 = [System.Convert]::ToBase64String($sigBytes)
    if ($OutSigFile) {
        [System.IO.File]::WriteAllText($OutSigFile, $sigB64, [System.Text.Encoding]::ASCII)
        Write-Host "[OK] Tanda tangan RSA-$($rsaKey.KeySize) tersimpan di: $OutSigFile" -ForegroundColor Green
    } else {
        Write-Output $sigB64
    }
    exit 0
}

function Resolve-SignTool {
    param([string]$Explicit)
    if ($Explicit -and (Test-Path $Explicit)) {
        return (Resolve-Path $Explicit).Path
    }
    foreach ($cand in @("target\release\trinity-sign-tool.exe", "target\debug\trinity-sign-tool.exe")) {
        if (Test-Path $cand) {
            return (Resolve-Path $cand).Path
        }
    }
    Write-Host "Membangun trinity-sign-tool (Pure Rust)..." -ForegroundColor Cyan
    cargo build --release -p iot-security --bin trinity-sign-tool
    if ($LASTEXITCODE -ne 0) {
        throw "Gagal mengompilasi trinity-sign-tool."
    }
    return (Resolve-Path "target\release\trinity-sign-tool.exe").Path
}

# ==========================================================
# 1. TANDA TANGAN MANIFEST KRIPTOGRAFI INTERNAL (RSA-4096 + SHA-256)
# ==========================================================
if (-not $SignExeOnly) {
    Write-Host "`n=== [1/2] Menandatangani Manifest Kriptografi Internal (Pure Rust) ===" -ForegroundColor Cyan

    $signTool = Resolve-SignTool -Explicit $SignToolPath
    $tmpPayload = Join-Path ([System.IO.Path]::GetTempPath()) ("qhiran_sig_payload_" + [Guid]::NewGuid().ToString("N") + ".json")
    $tmpCanon = Join-Path ([System.IO.Path]::GetTempPath()) ("qhiran_sig_canon_" + [Guid]::NewGuid().ToString("N") + ".bin")

    try {
        & $signTool prepare-manifest `
            --cer $resolvedCerOut `
            --root "." `
            --out-payload $tmpPayload `
            --out-canonical $tmpCanon

        if ($LASTEXITCODE -ne 0 -or -not (Test-Path $tmpCanon)) {
            throw "Gagal menyiapkan payload kanonikal manifest."
        }

        $canonBytes = [System.IO.File]::ReadAllBytes($tmpCanon)
        $sigBytes = $rsaKey.SignData(
            $canonBytes,
            [System.Security.Cryptography.HashAlgorithmName]::SHA256,
            [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
        )
        $sigB64 = [System.Convert]::ToBase64String($sigBytes)
        $keyBits = $rsaKey.KeySize

        & $signTool write-manifest `
            --payload $tmpPayload `
            --signature-b64 $sigB64 `
            --algorithm "RSA-$keyBits-PKCS1-v1_5-SHA256" `
            --out $ManifestPath

        if ($LASTEXITCODE -ne 0) {
            throw "Gagal menulis manifest bertanda tangan ke $ManifestPath."
        }
    } finally {
        Remove-Item $tmpPayload -Force -ErrorAction SilentlyContinue
        Remove-Item $tmpCanon -Force -ErrorAction SilentlyContinue
    }

    # Verifikasi langsung memakai Public Key .cer + hash seluruh berkas
    & $signTool verify-manifest --cer $resolvedCerOut --manifest $ManifestPath --root "."
    if ($LASTEXITCODE -ne 0) {
        throw "Verifikasi kriptografi manifest GAGAL!"
    }
    Write-Host "[OK] Manifest kriptografi RSA-$keyBits + SHA-256 tersimpan & TERVERIFIKASI: $ManifestPath" -ForegroundColor Green
}

# ==========================================================
# 2. TANDA TANGAN WINDOWS PE AUTHENTICODE (.exe)
# ==========================================================
if (-not $SignManifestOnly) {
    Write-Host "`n=== [2/2] Menandatangani Executable Windows (Authenticode SHA-256) ===" -ForegroundColor Cyan

    if (-not (Test-Path $ExePath)) {
        throw "File executable tidak ditemukan: $ExePath"
    }

    $signResult = $null
    if (-not $SkipTimestamp -and $TimestampServer) {
        try {
            Write-Host "Menandatangani dengan RFC 3161 Timestamp ($TimestampServer)..."
            $signResult = Set-AuthenticodeSignature `
                -FilePath $ExePath `
                -Certificate $cert `
                -HashAlgorithm SHA256 `
                -TimestampServer $TimestampServer `
                -ErrorAction Stop
        } catch {
            Write-Host "[INFO] Timestamp server tidak terjangkau, melanjutkan penandatanganan lokal SHA-256..." -ForegroundColor Yellow
            $signResult = $null
        }
    }

    if ($null -eq $signResult -or $signResult.Status -eq "NotSigned") {
        $signResult = Set-AuthenticodeSignature `
            -FilePath $ExePath `
            -Certificate $cert `
            -HashAlgorithm SHA256
    }

    $verify = Get-AuthenticodeSignature -FilePath $ExePath
    if ($verify.Status -eq "NotSigned" -or $verify.Status -eq "HashMismatch") {
        throw "Penandatanganan Authenticode GAGAL! Status: $($verify.Status) ($($verify.StatusMessage))"
    }

    $exeHash = (Get-FileHash -Path $ExePath -Algorithm SHA256).Hash
    Write-Host "[OK] Authenticode PE Digital Signature berhasil ditanamkan ke $ExePath!" -ForegroundColor Green
    Write-Host "  Signer Subject : $($verify.SignerCertificate.Subject)"
    Write-Host "  Algorithm      : $($verify.SignerCertificate.SignatureAlgorithm.FriendlyName)"
    Write-Host "  Thumbprint     : $($verify.SignerCertificate.Thumbprint)"
    Write-Host "  Timestamp      : $(if ($verify.TimeStamperCertificate) { $verify.TimeStamperCertificate.Subject } else { 'Lokal (tanpa TSA online)' })"
    Write-Host "  Windows Status : $($verify.Status) - $($verify.StatusMessage)"
    Write-Host "  SHA-256 (.exe) : $exeHash"
}
