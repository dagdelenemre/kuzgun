# Kuzgun

Hafif, ultra özelleştirilebilir, geliştirici ve siber güvenlik odaklı bir Windows tarayıcısı.
Tauri 2 (Rust) ve sistemdeki WebView2 motoruyla çalışır. Tasarım kararları ve yol haritası: [docs/KARARLAR.md](docs/KARARLAR.md).

## Çalıştırma
Gereksinimler: Rust, Node 22+, pnpm, WebView2 Runtime (Windows 11'de hazır gelir).

```powershell
pnpm install
pnpm tauri dev      # geliştirme
pnpm tauri build    # kurulum dosyası (NSIS)
```

## Şu an neler var (1. aşama, çekirdek)
- Dikey veya yatay sekmeler (`Ctrl+K` → "Dikey / yatay sekmeler"), kenar çubuğu sağda ya da solda
- Sabitlenmiş sekmeler, sürükle-bırak ile sıralama, kapatılan sekmeyi geri açma (`Ctrl+Shift+T`)
- Çalışma alanları: her alanın çerezleri, önbelleği ve oturumu birbirinden **tamamen ayrı** (`Ctrl+Alt+1..5`)
- Komut paleti (`Ctrl+K`): sekmeler, komutlar, temalar, geçmiş ve yer imleri, adres/arama
- Geçmiş (`Ctrl+H`) ve yer imleri (`Ctrl+D` ekle/kaldır, `Ctrl+Shift+O` liste); adres çubuğunda öneriler
- Brave'den yer imi ve geçmiş içe aktarma (Geçmiş veya Yer imleri sayfasındaki düğme; Brave açıkken de çalışır)
- `window.open` ile açılan pencereler açan sayfayla bağlantılı kalır (OAuth girişleri çalışır)
- Adres çubuğunda arama kısayolları: `gh tauri`, `cve log4j`, `shodan apache`, `crt example.com`…
- Sekme uyutma: arka plandaki sekme 5 dakika sonra uyutulur, 30 dakika sonra bellekten atılır (ayarlanabilir)
- Yeni sekme sayfası kabukta çizilir, hiçbir web süreci açmaz
- `config.toml` + CSS temaları, kaydedince anında uygulanır; TR/EN arayüz
- Mica/Acrylic pencere arka planı, oturumun geri yüklenmesi

## Güvenlik notları
- Sekmeler Tauri webview'i değil, ham WebView2 kontrolcüleri. Web sayfalarına hiçbir Tauri betiği enjekte edilmez ve sayfalar Rust komutlarını çağıramaz.
- Kabuk webview'i yalnızca uygulamanın kendi sayfalarında kalabilir (dışarıya gezinme engellenir) ve sıkı bir CSP ile çalışır.
- SmartScreen kapalıdır (ziyaret ettiğin URL'ler Microsoft'a gönderilmez).

## Dosyalar
| Yol | Ne |
|---|---|
| `%APPDATA%\dev.kuzgun.browser\config.toml` | Ayarlar |
| `%APPDATA%\dev.kuzgun.browser\themes\` | Kullanıcı temaları |
| `%LOCALAPPDATA%\dev.kuzgun.browser\session.json` | Açık sekmeler |
| `%LOCALAPPDATA%\dev.kuzgun.browser\kuzgun.db` | Geçmiş ve yer imleri (SQLite) |
| `%LOCALAPPDATA%\dev.kuzgun.browser\workspaces\<id>\` | Çalışma alanının tarayıcı verisi |
