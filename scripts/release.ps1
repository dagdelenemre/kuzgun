# Kuzgun sürüm paketi: imzalı NSIS kurulumu + otomatik güncelleme için latest.json üretir.
#
#   .\scripts\release.ps1 -BaseUrl "https://github.com/KULLANICI/kuzgun/releases/download/v0.2.0" -Notes "Neler değişti"
#
# Özel imza anahtarı depoda DEĞİLDİR (varsayılan: %USERPROFILE%\.tauri\kuzgun-updater.key).
# Anahtarı kaybedersen kurulu Kuzgun'lar yeni sürümleri kabul etmez: yedekle, kimseyle paylaşma.
# Çıktı: release\ klasörü (kurulum, .sig, latest.json) — hepsini sürüm sayfasına yükle;
# config'teki [updates].endpoint latest.json'un adresini göstermeli (örn. .../releases/latest/download/latest.json).
param(
  [Parameter(Mandatory = $true)][string]$BaseUrl,
  [string]$Notes = "",
  [string]$KeyPath = "$env:USERPROFILE\.tauri\kuzgun-updater.key"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not (Test-Path $KeyPath)) { throw "İmza anahtarı yok: $KeyPath  (oluştur: pnpm tauri signer generate -w `"$KeyPath`")" }

$conf = Get-Content "$root\src-tauri\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version

$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $KeyPath -Raw
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "" }
try {
  Push-Location $root
  pnpm tauri build
  if ($LASTEXITCODE -ne 0) { throw "derleme başarısız" }
} finally {
  Pop-Location
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
}

$nsis = "$root\src-tauri\target\release\bundle\nsis"
$setup = Get-ChildItem $nsis -Filter "*_${version}_x64-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "Kurulum dosyası bulunamadı ($nsis)" }
$sig = "$($setup.FullName).sig"
if (-not (Test-Path $sig)) { throw "İmza dosyası yok: $sig" }

$out = "$root\release"
New-Item -ItemType Directory -Force $out | Out-Null
# Dosya adında boşluk olmasın (URL'de sorun çıkarmasın).
$name = $setup.Name -replace ' ', '_'
Copy-Item $setup.FullName "$out\$name" -Force
Copy-Item $sig "$out\$name.sig" -Force

$latest = [ordered]@{
  version   = $version
  notes     = $Notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = (Get-Content $sig -Raw).Trim()
      url       = "$($BaseUrl.TrimEnd('/'))/$name"
    }
  }
}
[IO.File]::WriteAllText("$out\latest.json", ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
Write-Host "Hazır: $out" -ForegroundColor Green
Get-ChildItem $out | Format-Table Name, Length -AutoSize
