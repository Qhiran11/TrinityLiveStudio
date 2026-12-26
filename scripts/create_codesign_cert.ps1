<#
.SYNOPSIS
    Membuat sertifikat X.509 v3 RSA-4096 Code Signing resmi milik pembuat aplikasi (QHIRAN Studio).

.DESCRIPTION
    Menghasilkan pasangan kunci kriptografi asimetris X.509 Code Signing (EKU 1.3.6.1.5.5.7.3.3):
      - certs\qhiran_codesign.pfx : Private Key terenkripsi password (RAHASIA, otomatis di-gitignore)
      - certs\qhiran_codesign.cer : Public Certificate (aman di-commit & di-embed ke executable)

.EXAMPLE
    .\scripts\create_codesign_cert.ps1 -Password "PasswordRahasiaAnda"
    .\scripts\create_codesign_cert.ps1 -Password "PasswordRahasiaAnda" -InstallToCurrentUserStore
#>

param(
    [string]$Subject = "CN=QHIRAN, O=QHIRAN Studio, OU=Trinity Live Studio, L=Indonesia, C=ID",
    [int]$KeySize = 4096,
    [int]$ValidYears = 5,
    [string]$OutDir = "certs",
    [string]$Password = "",
    [switch]$Force,
    [switch]$InstallToCurrentUserStore
)

$ErrorActionPreference = "Stop"

$pfxPath = Join-Path $OutDir "qhiran_codesign.pfx"
$cerPath = Join-Path $OutDir "qhiran_codesign.cer"

if ((Test-Path $pfxPath) -and (-not $Force)) {
    Write-Host "[INFO] Sertifikat sudah ada di: $pfxPath" -ForegroundColor Yellow
    Write-Host "       Gunakan -Force jika benar-benar ingin membuat ulang (sidik jari akan berubah)." -ForegroundColor Yellow
    exit 0
}

if (-not $Password) {
    if ($env:CODESIGN_PFX_PASSWORD) {
        $Password = $env:CODESIGN_PFX_PASSWORD
    } else {
        $sec = Read-Host "Masukkan password untuk melindungi Private Key (.pfx)" -AsSecureString
        $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec)
        try {
            $Password = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr)
        } finally {
            [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        }
    }
}

if (-not $Password -or $Password.Length -lt 6) {
    throw "Password .pfx minimal 6 karakter demi keamanan private key."
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

Write-Host "=== Membuat Sertifikat X.509 v3 Code Signing (RSA-$KeySize / SHA-256) ===" -ForegroundColor Cyan
Write-Host "Subject : $Subject"

$rsa = [System.Security.Cryptography.RSA]::Create($KeySize)
try {
    $req = New-Object System.Security.Cryptography.X509Certificates.CertificateRequest(
        $Subject,
        $rsa,
        [System.Security.Cryptography.HashAlgorithmName]::SHA256,
        [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
    )

    $req.CertificateExtensions.Add(
        (New-Object System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension($false, $false, 0, $true))
    )
    $req.CertificateExtensions.Add(
        (New-Object System.Security.Cryptography.X509Certificates.X509KeyUsageExtension(
            [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,
            $true
        ))
    )
    $ekuOids = New-Object System.Security.Cryptography.OidCollection
    [void]$ekuOids.Add((New-Object System.Security.Cryptography.Oid("1.3.6.1.5.5.7.3.3", "Code Signing")))
    $req.CertificateExtensions.Add(
        (New-Object System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension($ekuOids, $true))
    )
    $req.CertificateExtensions.Add(
        (New-Object System.Security.Cryptography.X509Certificates.X509SubjectKeyIdentifierExtension($req.PublicKey, $false))
    )

    $notBefore = [DateTimeOffset]::UtcNow.AddMinutes(-5)
    $notAfter = [DateTimeOffset]::UtcNow.AddYears($ValidYears)
    $cert = $req.CreateSelfSigned($notBefore, $notAfter)

    $resolvedOut = (Resolve-Path $OutDir).Path
    $pfxBytes = $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $Password)
    [System.IO.File]::WriteAllBytes((Join-Path $resolvedOut "qhiran_codesign.pfx"), $pfxBytes)

    $cerBytes = $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
    [System.IO.File]::WriteAllBytes((Join-Path $resolvedOut "qhiran_codesign.cer"), $cerBytes)

    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    $fp256 = ([System.BitConverter]::ToString($sha256.ComputeHash($cerBytes))).Replace("-", ":")

    Write-Host "`n[BERHASIL] Sertifikat Code Signing berhasil dibuat!" -ForegroundColor Green
    Write-Host "  Private Key (.pfx) : $pfxPath  (RAHASIA - JANGAN PERNAH COMMIT KE GIT!)" -ForegroundColor Yellow
    Write-Host "  Public Cert (.cer) : $cerPath  (Aman dibundle & di-commit)" -ForegroundColor Green
    Write-Host "  Thumbprint SHA-1   : $($cert.Thumbprint)"
    Write-Host "  Thumbprint SHA-256 : $fp256"
    Write-Host "  Berlaku Hingga     : $($cert.NotAfter.ToUniversalTime().ToString('yyyy-MM-dd HH:mm:ss UTC'))"

    if ($InstallToCurrentUserStore) {
        Write-Host "`nMemasang Public Certificate (.cer) ke Windows CurrentUser Trusted Root & Trusted Publisher..." -ForegroundColor Cyan
        $pubCert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2((Resolve-Path $cerPath).Path)
        foreach ($storeName in @("Root", "TrustedPublisher")) {
            $store = New-Object System.Security.Cryptography.X509Certificates.X509Store($storeName, "CurrentUser")
            $store.Open("ReadWrite")
            $store.Add($pubCert)
            $store.Close()
        }
        Write-Host "[OK] Sertifikat publik terpasang di CurrentUser store." -ForegroundColor Green
    }
} finally {
    $rsa.Dispose()
}
