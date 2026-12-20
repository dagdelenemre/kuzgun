<p align="center"><img src="docs/brand/kuzgun-logo.svg" width="128" alt="Kuzgun logosu"></p>

<h1 align="center">Kuzgun</h1>

<p align="center">
  <a href="https://github.com/dagdelenemre/kuzgun/releases/latest"><img src="https://img.shields.io/github/v/release/dagdelenemre/kuzgun?label=s%C3%BCr%C3%BCm" alt="Son sürüm"></a>
  <a href="https://github.com/dagdelenemre/kuzgun/actions/workflows/ci.yml"><img src="https://github.com/dagdelenemre/kuzgun/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MPL--2.0-blue" alt="Lisans: MPL-2.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20%7C%20Linux-0078d4" alt="Platform">
  <img src="https://img.shields.io/badge/durum-beta-orange" alt="Durum: beta">
</p>

<p align="center">
  Hafif, ultra özelleştirilebilir, geliştirici ve siber güvenlik odaklı bir Windows tarayıcısı.<br>
  Tauri 2 (Rust) ve sistemdeki WebView2 motoruyla çalışır.
</p>

<p align="center"><a href="docs/KULLANIM.md">Kullanım kılavuzu</a> · <a href="#english">English</a> · <a href="docs/KARARLAR.md">Tasarım kararları</a> · <a href="CONTRIBUTING.md">Katkı</a> · <a href="SECURITY.md">Güvenlik</a></p>

> **Beta:** Kuzgun aktif geliştirme altında. Günlük kullanıma uygun ama hatalarla karşılaşabilirsin;
> [bildirirsen](https://github.com/dagdelenemre/kuzgun/issues/new/choose) hızla düzeltilir.

## Belgeler
| Belge | İçerik |
|---|---|
| **[Kullanım kılavuzu](docs/KULLANIM.md)** | Her özellik nasıl kullanılır: kurulum, varsayılan tarayıcı, sekmeler, çalışma alanları, ağ modları (Tor, Anti-DPI, WireGuard, Burp), siber araçlar, Kali paneli, kısayollar, tüm `config.toml` ayarları, sorun giderme |
| [Temalar](docs/TEMALAR.md) | Kendi CSS temanı yazmak |
| [Modüller](docs/MODULLER.md) | JS modül API'si: Kuzgun'a komut ve panel eklemek |
| [Tasarım kararları](docs/KARARLAR.md) | Neden Tauri/WebView2, mimari, yol haritası |
| [Katkı rehberi](CONTRIBUTING.md) · [Güvenlik](SECURITY.md) · [Değişiklikler](CHANGELOG.md) | Geliştirme, açık bildirme, sürüm notları |

## İndir
[Son sürümün](https://github.com/dagdelenemre/kuzgun/releases/latest) `Kuzgun_x.y.z_x64-setup.exe` dosyasını indirip kur.
Sonraki sürümler uygulama içinden güncellenir (Ayarlar → Genel → Güncellemeler); paketler imzalıdır.

> Kurulum dosyası henüz bir kod imzalama sertifikasıyla imzalı olmadığından Windows SmartScreen "Windows bilgisayarınızı
> korudu / tanınmayan yayımcı" uyarısı gösterebilir: **Ek bilgi → Yine de çalıştır**. Bu bir virüs uyarısı değildir
> (Defender dosyayı temiz bulur); ayrıntı: [Sorun giderme](docs/KULLANIM.md#20-sorun-giderme). Emin olmak istersen kaynaktan derleyebilirsin.

### Linux (beta)
Linux sürümü aynı arayüzü ve ağ katmanını **WebKitGTK** motoruyla çalıştırır. Sürüm sayfasında `.deb` (Debian, Ubuntu,
Kali, Mint), `.rpm` (Fedora, openSUSE) ve her dağıtımda çalışan `.AppImage` bulunur. AppImage sürümü uygulama içinden
güncellenir; deb/rpm kurulumları güncellenirken yönetici parolası sorulur.

Windows'takiyle aynı olanlar: sekmeler, çalışma alanları, bölünmüş görünüm, alan başına Tor / Anti-DPI / WireGuard / proxy,
DoH, reklam engelleyici, parmak izi gürültüsü, şifreli yerel veri, istek tekrarlayıcı, kod çözücü, kullanıcı betikleri,
temalar. Tor modunda saat dilimi UTC'ye, dil `en-US`'ye çekilir; tarayıcı kimliği ve `navigator.platform` Mac'teki
Safari gibi görünür (motor WebKit olduğu için en tutarlı kalabalık bu). Terminal paneli WSL yerine sistemin kendi kabuğunu açar.

**Araçlar kurulumla gelir:** deb ve rpm paketleri terminal panelindeki araçları (nmap, sqlmap, ffuf, gobuster, nikto,
hydra, john, hashcat, proxychains…) önerilen paket olarak kurar; dağıtımda bulunmayanlar atlanır, Kali'de hepsi bulunur.
İstemezsen `apt install --no-install-recommends ./Kuzgun_*.deb`. AppImage ile ya da öneriler kapalı kurulduysa terminal
paneli eksik araçları gösterir ve **Araçları kur** ile apt / dnf / pacman / zypper'dan kurar.

**Araç paneli:** Ağ (istekler, yanıt başlıkları ve gövdesi), Sertifika ve Depolama (HttpOnly dahil çerezler,
localStorage / sessionStorage) sekmeleri WebKit'in kendi API'leriyle çalışır. İstek başlıklarını WebKit sonradan eklediği için
Ağ sekmesinde görünmez. Başlık kuralları bir WebKit web süreci eklentisiyle uygulanır; `Accept-Language` ve
`Accept-Encoding` yalnızca değiştirilebilir, silinemez.

WebKitGTK'nin sunmadığı için Linux'ta **olmayanlar**: Chrome eklentileri, pencere efektleri (Mica), sekme uyutma (WebKit
gizli sekmeleri kendisi yavaşlatır; arka plandaki sekmeler süre dolunca bellekten atılır) ve engellenen istek sayacı
(WebKit engellenen istekleri bildirmez). Görüntülü/sesli arama (WebRTC): bugün hiçbir dağıtımın WebKitGTK paketinde yok;
WebKitGTK 2.56 ile gelecek. Kuzgun onu doğrudan modda açar, proxy'li modlarda IP sızmasın diye kapalı tutar.

**Kaynak kullanımı:** WebKit gizli sekmeleri kendisi yavaşlatır; ölçümde arka plandaki sekmeler toplam %0,3 işlemci
kullandı (Windows'ta %1,1). Bellekten atma Windows'taki gibi çalışır. WebKit sayfa başına Chromium'dan daha çok bellek
kullanır: aynı 6 sitede Linux ~1,3-1,5 GB, Windows ~0,7 GB özel bellek. Düşük bellek modunda (`low_memory_background`,
varsayılan açık) ~340 MB'ı aşan web süreçleri önbelleklerini boşaltır; ağır bir sayfada denemelerin çoğunda bellek ~%28
azaldı (WebKit temizliği zamanlamaya bağlı yaptığı için her seferinde değil). İlk açılışta ve 4 günde
bir reklam engelleme listeleri WebKit kurallarına derlenir (~15 sn yoğun işlemci).

**Tor modunda kimlik** (WebKit olduğu için Mac'teki Safari): tarayıcı kimliği, `navigator.platform`, WebGL ekran kartı
bilgisi, saat dilimi (UTC) ve dil (`en-US`); blob/data adresli Web Worker'larda da. Yine de Tor Browser düzeyinde değildir:
yüklü yazı tipleri ve sitenin kendi sunucusundan yüklenen worker'lar Linux'u gösterebilir. Gerçek anonimlik için Tor Browser.
Geçici alanların çerez ve önbelleği Linux'ta hiç diske yazılmaz.
Yerel veri şifrelemesinin anahtarı profil klasöründe 0600 izinli bir dosyadadır: başka kullanıcılara karşı korur, disk
şifrelemesinin yerini tutmaz.

İlk açılışta Kuzgun varsayılan tarayıcın olmak isteyip istemediğini sorar; ayrıntı: [kılavuz §2](docs/KULLANIM.md#2-varsayılan-tarayıcı-yapmak).

**Öne çıkanlar:** dikey/yatay sekmeler · çalışma alanları · bölünmüş görünüm · komut paleti · alan başına Tor / WireGuard /
Anti-DPI / proxy · dahili reklam engelleyici · Chrome eklentileri · DoH · parmak izi koruması · şifreli yerel veri ·
geliştirici/siber araçları (CDP denetçi, istek tekrarlayıcı, çerez düzenleyici, kod çözücü) · sayfanın yanına yapışan Kali (WSL2) terminali ·
CSS temaları ve JS modül API'si · `config.toml` ile her şey.

<p align="center">
  <img src="docs/screenshots/1-ana.png" width="49%" alt="Dikey sekmeler, çalışma alanları ve ağ rozeti">
  <img src="docs/screenshots/2-araclar.png" width="49%" alt="Siber araçlar paneli: sekmenin tüm ağ istekleri">
  <img src="docs/screenshots/3-kali.png" width="49%" alt="Sayfanın altına yapışan terminal paneli ve araç menüsü">
  <img src="docs/screenshots/4-ayarlar.png" width="49%" alt="Görsel ayarlar sayfası">
</p>

## Çalıştırma
Gereksinimler: Rust 1.92+ (Tor istemcisi Arti için), Node 22+, pnpm, WebView2 Runtime (Windows 11'de hazır gelir).

```powershell
pnpm install
pnpm tauri dev      # geliştirme
.\scripts\release.ps1 -BaseUrl "https://…/v0.2.0"   # imzalı kurulum + latest.json (release\ klasörü)
```

`createUpdaterArtifacts` açık olduğu için kurulum paketi imza anahtarıyla üretilir; düz `pnpm tauri build` anahtar
olmadan hata verir, `scripts/release.ps1` kullan. Anahtar depoda değil: `%USERPROFILE%\.tauri\kuzgun-updater.key`
(yedekle; kaybolursa kurulu sürümler yeni paketleri kabul etmez). Anahtarsız hızlı derleme: `pnpm tauri build --no-bundle`.

**Linux'ta derleme:** `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev pkg-config` paketleri,
ardından `pnpm install && pnpm tauri dev`. Paketler (deb/rpm/AppImage) GitHub Actions'taki "Linux paketleri" iş akışıyla
Ubuntu 22.04 üzerinde üretilir; güncelleme imzası yerelde atılır (`scripts/release.ps1 -LinuxRun <çalışma no>`).

**Yalıtılmış profil / taşınabilir kullanım:** `KUZGUN_PROFILE_DIR=C:\yol` ayarlanırsa config ve veriler o klasörde tutulur
(ör. test ya da USB'den kullanım). Aynı profili kullanan ikinci bir Kuzgun açılmaz, var olan pencere öne gelir.

## Otomatik güncelleme
Ayarlar → Genel → Güncellemeler. `[updates].endpoint` bir `latest.json` adresini (https) gösterir; ör. GitHub Releases'ta
`https://github.com/KULLANICI/kuzgun/releases/latest/download/latest.json`. Açılışta denetlenir ve yalnızca **bildirilir**;
"Kur ve yeniden başlat" ile indirilir, imzası doğrulanır, sessiz kurulumla güncellenip yeniden açılır.
Yeni sürüm yayınlamak: sürüm numarasını (`tauri.conf.json`, `Cargo.toml`, `package.json`) artır, `scripts/release.ps1`
çalıştır, `release\` içindeki üç dosyayı sürüm sayfasına yükle.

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

## Ağ ve gizlilik (2. aşama)
Her çalışma alanının trafiği tarayıcının içindeki yerel bir SOCKS5 yönlendiricisinden geçer. Mod alan başına seçilir
(kenar çubuğunun altındaki ağ rozeti ya da `Ctrl+K` → "Ağ: …"). Değişiklik anında uygulanır, açık bağlantılar kesilip
yeni yoldan yeniden kurulur. Seçilen yol çalışmazsa bağlantı **başarısız olur**, asla sessizce doğrudan bağlantıya düşmez.

| Mod | Ne yapar |
|---|---|
| Doğrudan | Normal bağlantı. `fast_direct = true` (varsayılan): yerel proxy atlanır, Chromium'un kendi ağ yığını (QUIC, HTTP/3) kullanılır, en hızlısı; DNS'i sistem çözer — gizlilik için Windows'ta DNS şifrelemesini aç. `false`: DNS şifreli (DoH) ve yerel proxy'den |
| Anti-DPI | TLS ClientHello alan adının ortasından iki TLS kaydına ve iki TCP segmentine bölünür (SNI tabanlı engellemeyi aşar) |
| Tor | Gömülü Arti istemcisi; .onion siteleri açılır; alanlar ayrı devre kullanır; `Ctrl+Shift+U` yeni kimlik. Aramalar DuckDuckGo'nun .onion adresine gider (`search.tor_engine`): çıkış düğümü ve doğrulama ekranı olmadan |
| WireGuard | `network.wireguard_config` içindeki .conf ile kullanıcı alanında tünel; DNS de tünelden |
| Proxy | `network.upstream_proxy` (ör. Burp: `http://127.0.0.1:8080`, veya `socks5://…`). Burp/ZAP **açık olmalı**; değilse sayfa açılmaz, bildirim çıkar ve rozet kırmızı yanar |

Diğer korumalar:
- **Reklam/izleyici engelleme:** Brave'in adblock-rust motoru + EasyList, EasyPrivacy, uBlock listeleri. Adres çubuğundaki kalkan engellenen istek sayısını gösterir; tıklayınca o sitede kapatır/açar.
- **WebRTC sızıntısı:** proxy dışı UDP kapalı; yerel DNS tamamen kapalı (tüm adlar proxy'de çözülür).
- **Parmak izi:** Canvas / WebGL / ses okumalarına site+oturum başına sabit gürültü; WebGL ekran kartı adı genel bir adla değiştirilir.
- **İzleyici önleme:** WebView2'nin "katı" (strict) izleme önleme düzeyi.
- **Yerel veri şifreleme:** geçmiş, yer imleri ve oturum diskte DPAPI ile şifreli (`kuzgun.db.enc`, `session.json.enc`).
- **Geçici alanlar:** `Ctrl+K` → "Bu alanı geçici yap": geçmiş tutulmaz, sekmeler hatırlanmaz, çerez ve önbellek her açılışta silinir.

**Hız:** proxy'li modlarda alan başına 4 yerel SOCKS portu ve bir PAC betiği kullanılır; Chromium'un "proxy başına
32 bağlantı" sınırı böylece kalkar. Tor doğası gereği yavaştır (trafik 3 düğümden geçer); ilk açılışta devre kurulumu
birkaç saniye sürer.

**Dürüst sınırlar:** Tor modu IP adresini gizler ama Tor Browser'ın anonimliğini sağlamaz (Chromium parmak izi tek tipleştirilemez).
Yerel SOCKS portları yalnızca 127.0.0.1'e açıktır, ama aynı bilgisayardaki başka bir program da bunlara bağlanabilir.

## Siber araçlar (3. aşama)
`Ctrl+Shift+E` sağda bir araç paneli açar (genişliği kenarından sürüklenir). Panel yalnızca açıkken çalışır; kapalıyken ek maliyeti yoktur.

| Panel | Ne yapar |
|---|---|
| Ağ | Sekmenin tüm istekleri (Chrome DevTools Protocol): süzme, tür filtreleri, ham istek/yanıt başlıkları (çerezler dahil), gövde, "cURL kopyala", "Tekrarla'ya gönder" |
| Tekrarla | İsteği düzenleyip yeniden gönder; istek **alanın ağ yolundan** geçer (Tor/Burp/Anti-DPI). Yönlendirmeler izlenmez, "geçersiz TLS'yi kabul et" seçeneği var |
| Depolama | Çerezler (HttpOnly dahil), localStorage, sessionStorage: düzenle, sil, ekle; tümünü JSON olarak panoya kopyala/içe aktar; JWT değerleri tanınır |
| Sertifika | TLS sürümü, şifre takımı, konu/veren/SAN, geçerlilik; tüm zincir için SHA-256/SHA-1 parmak izi, PEM kopyalama |
| Kodçözücü | Zincirlenebilir işlemler (Base64, URL, HTML, Hex, Unicode, JWT, MD5/SHA, JSON, Unix zamanı…); girdiye göre öneri. Sayfada seçilen metin: sağ tık → "Kodçözücüye gönder" (`Ctrl+Shift+Y` paneli açar) |
| Kurallar | Alana özel Burp/ZAP adresi ve "proxy sertifikasına güven"; istek başlığı kuralları (ör. `X-Forwarded-For` koy, `Referer` sil) |

**Burp ile kullanım:** Kurallar → alan proxy'si `http://127.0.0.1:8080`, "sertifikasını kabul et"i işaretle, "Bu alanı Proxy moduna al".
Sertifika hataları yalnızca o alan Proxy modundayken ve bu izin açıkken kabul edilir; diğer alanlarda Chromium'un uyarısı aynen kalır.

## Güç özellikleri (4. aşama)
- **Ayarlar sayfası** (`Ctrl+,`): tema, renk, köşeler, yazı tipi, yerleşim, performans, ağ, gizlilik, Chrome eklentileri,
  modüller ve kısayollar; her değişiklik anında uygulanır ve `config.toml`'a yazılır (yorumlar korunur).
- **Bölünmüş görünüm:** `Ctrl+Alt+S` sonraki sekmeyi yanına ekler (en fazla 4), `Ctrl+K` → "Yanına böl: …" istediğin sekmeyi.
  Düzen: yan yana / üst üste / ızgara. Tıkladığın bölme aktif sekme olur. `Ctrl+Alt+W` kapatır.
- **Kullanıcı betikleri ve stilleri:** `%APPDATA%\dev.kuzgun.browser\scripts\*.user.js` / `*.user.css`, Tampermonkey başlıkları
  (`@match`, `@exclude`, `@run-at`, `@noframes`). Araç paneli → Betikler: "bu siteye betik/stil" şablonu açar; kaydedince geçerli olur.
- **Chrome eklentileri (paketlenmemiş):** Ayarlar → Chrome eklentileri → klasör yolu. Her çalışma alanının profiline kurulur.
  WebView2 eklenti araç çubuğu göstermez; açılır pencere / seçenekler sayfası "Aç" ile sekmede açılır.
- **Modüller (JS API):** kabuğa komut ve panel ekleyen ES modülleri. Tüm yetkiyle çalışır, yalnızca adıyla etkinleştirilenler yüklenir.
  Belge: [docs/MODULLER.md](docs/MODULLER.md).

## Kali (WSL2) terminal paneli — `Ctrl+Shift+K`
Sayfanın **sağına ya da altına** yapışan terminal paneli; Windows'un WSL2 altyapısı üzerindeki Kali Linux'a bağlanır.
VirtualBox/VMware gerekmez: WSL2 arka planda görünmez, hafif bir çekirdek çalıştırır, 1-2 saniyede açılır.
Panel `Ctrl+Shift+K`, kenar çubuğundaki terminal düğmesi ya da komut paleti ile açılıp kapanır; kapatınca terminaller çalışmaya devam eder.

- **Kurulum:** Kali yoksa panelde "Kali'yi kur" çıkar; `wsl --install -d kali-linux` panelin terminalinde çalışır
  (WSL kapalıysa önce o etkinleşir; yönetici izni ve bir kez yeniden başlatma gerekebilir). Sonunda kullanıcı adı/parola sorulur.
- **Hedef:** aktif sekmeyi kendiliğinden izler; tıklayıp elle değiştirebilirsin (↻ ile yeniden izlemeye döner).
- **Araçlar menüsü:** aranabilir liste (nmap, whatweb, subfinder, nikto, gobuster, ffuf, sqlmap, nuclei, hydra, msfconsole,
  Burp/ZAP/Wireshark…) ve apt paketleri. Seçince komut hedefle doldurulup terminale **yazılır**, Enter'a sen basarsın.
  Hedef kabuk için tırnaklanır (adresteki `;`, `$()` ya da satır sonu komut olarak çalışmaz).
- **Terminaller:** Kali, Kali (root), PowerShell, cmd; birden çok oturum. Kopyala/yapıştır `Ctrl+Shift+C / V`;
  terminalde `Ctrl+harf` kısayolları kabuğa gider (Ctrl+W, Ctrl+R…). Arayüzlü araçlar Windows 11'in WSLg'siyle ayrı pencerede açılır.

### Kali'yi Kuzgun ağından geçirmek
Kuzgun'un ağ modları (Tor, Anti-DPI, WireGuard, Proxy) normalde yalnızca **tarayıcı sekmelerine** uygulanır; Kali kendi
sanal ağından doğrudan çıkar. Paneldeki **Doğrudan / Kuzgun ağı** düğmesi açıkken yeni Kali terminalleri o alanın ağ modundan çıkar:

- `http_proxy` / `https_proxy` / `ALL_PROXY` ayarlı gelir: curl, wget, apt, Python ve Go araçları (nuclei, ffuf, gobuster, subfinder…) otomatik geçer.
  Kuzgun'un yerel yönlendiricisi aynı portta hem SOCKS5 hem HTTP proxy (CONNECT + düz HTTP) konuşur.
- Diğer araçlar `proxychains4` ile sarılır (menü bunu kendisi yapar; DNS de uzakta çözülür). nmap bu modda `-sT -Pn` ile çalışır.
- **Sınır:** ham paketler (nmap `-sS`, ping, UDP, traceroute) hiçbir proxy'den geçemez; bunlar doğrudan gider ya da çalışmaz.
  Kuzgun bunu engelleyemez; anonimlik gerekiyorsa yalnızca TCP araçları kullan.
- Kali'nin Kuzgun'a ulaşabilmesi için WSL **mirrored** ağ modunda olmalı. İlk açışta Kuzgun onayını ister,
  `%USERPROFILE%\.wslconfig` dosyasını günceller (eskisi `.wslconfig.kuzgun-yedek`) ve WSL'i yeniden başlatır. Windows 11 22H2+ gerekir.

Yalnızca sahibi olduğun ya da test etme iznin olan sistemlerde kullan.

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

## Lisans
Kuzgun, [Mozilla Public License 2.0](LICENSE) ile lisanslanmış özgür yazılımdır. Logo ve marka görselleri
(`docs/brand/`, `src-tauri/icons/`, `src-tauri/installer/`) de aynı lisansla dağıtılır.

Kısaca: Kuzgun'u kullanabilir, değiştirebilir ve dağıtabilirsin. Kuzgun'un bir dosyasını değiştirip dağıtırsan
o dosyanın kaynağını MPL-2.0 ile açık tutman gerekir; kendi yazdığın ayrı dosyalar (ör. modüllerin, temaların) senin
seçtiğin lisansla kalabilir.

```
This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
```

Kuzgun'un kullandığı üçüncü taraf bileşenler kendi lisanslarıyla gelir (Tauri, Arti, adblock-rust, boringtun, smoltcp,
Svelte…); ayrıntılar `src-tauri/Cargo.lock` ve `pnpm-lock.yaml` içindeki paketlerin kendi lisans dosyalarında.
Engelleme listeleri (EasyList, uBlock) tarayıcıyla dağıtılmaz, çalışırken indirilir.

---

## English
> **Beta.** Kuzgun is under active development; please report issues on GitHub.

**Kuzgun** (Turkish for *raven*) is a lightweight, highly customizable Windows browser for developers and security
people, built with Tauri 2 (Rust) on the system WebView2 engine. The UI is available in Turkish and English
(Settings → General → Language).

- **Tabs & workspaces:** vertical or horizontal tabs, workspaces with their own isolated browser profile, split view, command palette (`Ctrl+K`).
- **Network per workspace:** direct, Anti-DPI (TLS ClientHello splitting), embedded Tor (Arti), userspace WireGuard, or an upstream proxy such as Burp. If the chosen path fails, it never silently falls back to a direct connection.
- **Privacy:** built-in adblock-rust engine, DNS-over-HTTPS, WebRTC leak protection, fingerprint noise, DPAPI-encrypted local data.
- **Tools:** CDP inspector, request repeater, cookie/storage editor, decoder, header rules, user scripts, and a Kali Linux (WSL2) terminal panel docked beside the page (`Ctrl+Shift+K`), optionally routed through the workspace's network mode.
- **Customization:** visual settings, `config.toml` with live reload, CSS themes, JS module API, Chrome extensions.
- **Updates:** signed auto-updates from GitHub Releases.

**Linux (beta):** `.deb`, `.rpm` and `.AppImage` builds run the same UI and network stack on WebKitGTK. The Network,
Certificate and Storage tools and header rules work through WebKit's own APIs. Not available on Linux because WebKitGTK
lacks them: Chrome extensions, window effects, tab suspension and the blocked-request counter; WebRTC arrives with
WebKitGTK 2.56. In Tor mode the timezone is UTC, the language `en-US`, and the user agent, `navigator.platform` and WebGL
look like Safari on macOS; installed fonts can still reveal Linux, so use Tor Browser for real anonymity.

Build from source: `pnpm install` then `pnpm tauri dev` (Rust 1.92+, Node 22+, pnpm; on Linux also `libwebkit2gtk-4.1-dev`). Contributions are welcome in English
or Turkish: see [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately: [SECURITY.md](SECURITY.md).
Licensed under the [Mozilla Public License 2.0](LICENSE).
