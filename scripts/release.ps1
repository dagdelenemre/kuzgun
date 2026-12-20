# Kuzgun sürüm paketi: imzalı NSIS kurulumu + otomatik güncelleme için latest.json üretir.
#
#   .\scripts\release.ps1 -BaseUrl "https://github.com/KULLANICI/kuzgun/releases/download/v0.2.0" -Notes "Neler değişti"
#
# Linux da eklenecekse önce GitHub'da "Linux paketleri" iş akışını çalıştır, sonra -LinuxRun ile o çalışmanın
# numarasını ver: deb/rpm/AppImage indirilir, burada (anahtar bu bilgisayardan çıkmadan) imzalanır ve
# latest.json'a "linux-x86_64" olarak eklenir.
#
#   .\scripts\release.ps1 -BaseUrl "..." -Notes "..." -LinuxRun 1234567890
#
# Özel imza anahtarı depoda DEĞİLDİR (varsayılan: %USERPROFILE%\.tauri\kuzgun-updater.key).
# Anahtarı kaybedersen kurulu Kuzgun'lar yeni sürümleri kabul etmez: yedekle, kimseyle paylaşma.
# Anahtar parolalıysa betikten önce $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD'u ayarla; ayarlanmazsa parolasız sayılır.
# Çıktı: release\ klasörü (kurulum, .sig, latest.json) — hepsini sürüm sayfasına yükle;
# config'teki [updates].endpoint latest.json'un adresini göstermeli (örn. .../releases/latest/download/latest.json).
param(
  [Parameter(Mandatory = $true)][string]$BaseUrl,
  [string]$Notes = "",
  [string]$KeyPath = "$env:USERPROFILE\.tauri\kuzgun-updater.key",
  [string]$LinuxRun = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not (Test-Path $KeyPath)) { throw "İmza anahtarı yok: $KeyPath  (oluştur: pnpm tauri signer generate -w `"$KeyPath`")" }

$conf = Get-Content "$root\src-tauri\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version

$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $KeyPath -Raw
# Parolasız anahtar için parola değişkeni boş ama TANIMLI olmalı; yoksa Tauri "Password:" diye sorar.
# PowerShell'de $env:X = "" değişkeni sildiğinden boş değer doğrudan Windows API'siyle yazılır.
if ($null -eq $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
  Add-Type -Namespace KuzgunRelease -Name Env -MemberDefinition `
    '[DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern bool SetEnvironmentVariable(string name, string value);'
  [void][KuzgunRelease.Env]::SetEnvironmentVariable("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", "")
}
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

$platforms = [ordered]@{
  "windows-x86_64" = [ordered]@{
    signature = (Get-Content $sig -Raw).Trim()
    url       = "$($BaseUrl.TrimEnd('/'))/$name"
  }
}

if ($LinuxRun) {
  $tmp = Join-Path $env:TEMP "kuzgun-linux-$LinuxRun"
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  gh run download $LinuxRun -n kuzgun-linux -D $tmp
  if ($LASTEXITCODE -ne 0) { throw "Linux paketleri indirilemedi (çalışma $LinuxRun)" }
  $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $KeyPath -Raw
  try {
    # Güncelleyici, kurulum türüne göre önce "linux-x86_64-<tür>" anahtarına bakar.
    $kinds = @{ "*.AppImage" = "appimage"; "*.deb" = "deb"; "*.rpm" = "rpm" }
    foreach ($pattern in $kinds.Keys) {
      $file = Get-ChildItem $tmp -Recurse -Filter $pattern | Where-Object { $_.Name -like "*$version*" } | Select-Object -First 1
      if (-not $file) { throw "Linux paketi yok: $pattern ($version)" }
      $fname = $file.Name -replace ' ', '_'
      Copy-Item $file.FullName "$out\$fname" -Force
      Push-Location $root
      pnpm tauri signer sign --app-version $version "$out\$fname"
      $code = $LASTEXITCODE
      Pop-Location
      if ($code -ne 0) { throw "imzalanamadı: $fname" }
      $entry = [ordered]@{
        signature = (Get-Content "$out\$fname.sig" -Raw).Trim()
        url       = "$($BaseUrl.TrimEnd('/'))/$fname"
      }
      $platforms["linux-x86_64-$($kinds[$pattern])"] = $entry
      if ($kinds[$pattern] -eq "appimage") { $platforms["linux-x86_64"] = $entry }
    }
  } finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
  }
}

$latest = [ordered]@{
  version   = $version
  notes     = $Notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = $platforms
}
[IO.File]::WriteAllText("$out\latest.json", ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
Write-Host "Hazır: $out" -ForegroundColor Green
Get-ChildItem $out | Format-Table Name, Length -AutoSize
