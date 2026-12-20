# Değişiklik günlüğü

Biçim [Keep a Changelog](https://keepachangelog.com/tr-TR/1.1.0/) esaslıdır; sürüm numaraları [SemVer](https://semver.org/lang/tr/) izler.

## [Yayımlanmadı]

### Eklendi
- **Linux sürümü (beta):** WebKitGTK motoruyla deb, rpm ve AppImage paketleri. Sekmeler, çalışma alanları, bölünmüş
  görünüm, alan başına Tor / Anti-DPI / WireGuard / proxy, reklam engelleyici (WebKit içerik engelleyici kuralları),
  şifreli yerel veri ve terminal paneli (sistemin kendi kabuğu) Linux'ta da çalışır. Tor modunda saat dilimi ve dil
  motor düzeyinde gizlenir; tarayıcı kimliği ve platform Mac'teki Safari gibi görünür. Chrome eklentileri ve pencere efektleri
  Linux'ta yoktur.
- **Linux araç paneli:** Ağ, Sertifika ve Depolama sekmeleri ile başlık kuralları (WebKit web süreci eklentisi).
- **Linux Tor kimliği:** WebGL ekran kartı ve blob/data Worker'lardaki platform da Mac'teki Safari'yle uyumlu.
- **Linux'ta düşük bellek modu:** ~340 MB'ı aşan web süreçleri önbelleklerini boşaltır (ağır sayfada ~%28 daha az
  bellek); reklam engelleme listeleri derlendikten sonra boşalan bellek sisteme geri verilir.

### Değişti
- reqwest 0.13 ve toml_edit 0.25'e geçildi: aynı kütüphanelerin ikinci kopyaları ikiliden çıktı.
- Tauri 2.13'e geçildi (`@tauri-apps/api` 2.13 ile aynı sürüm). Linux'ta WebKitGTK bağlamaları da yenilendi
  (webkit2gtk 3, gtk 0.19, glib 0.22).
- toml 1.2'ye geçildi; serde, tokio, adblock, rand, Svelte ve Vite güncellendi.

### Düzeltildi
- Linux: pencere düğmeleri (küçült, büyüt, kapat) boş kutu olarak görünüyordu; artık SVG ile çiziliyor.
- Linux: arka plan rengi belirtmeyen sayfalar koyu zeminde siyah yazıyla açılıyor, okunmuyordu. Varsayılan zemin
  artık beyaz (Windows'taki gibi).
- **WireGuard modu hiç çalışmıyordu** (Windows'ta da): tünel kuruluyor, el sıkışma oluyor ama sayfalar yüklenmiyordu.
  Bağlantı tünel içinde kurulurken tarayıcıya giden akış erkenden kapatılıyordu. Ayrıca DNS'ten önce IPv6 yanıtı
  gelince, tünelde IPv6 adresi olmadığı halde ona bağlanılmaya çalışılıyordu.
- Parmak izi korumasının değiştirdiği fonksiyonların adı boş kalıyordu (`getParameter.name === ""`); siteler bunu
  fark edebiliyordu. Ad ve parametre sayısı artık özgünüyle aynı (Windows'ta da).
- Kuzgun bir bağlantıyla başlatılınca yanında gereksiz bir boş ana sayfa sekmesi açılıyordu.

## [0.2.5] — 2026-12-11 (beta)

### Düzeltildi
- **Kuzgun arka planda çalışırken penceresi kayboluyordu** (0.2.3'te gelen hata): pencere simge durumundayken bir
  bağlantı gelince ya da uzun açık kalınca pencere ekrandan ve görev çubuğundan gidiyor, süreç arka planda kalıyordu;
  sonraki açma denemeleri de bu görünmez kopyaya takılıyordu. Pencere hatırlama özelliği pencereyi Windows'un kendi
  işleviyle gösterip Tauri'ye bildirmiyordu; Tauri pencereyi gizli sanıp gerçekten gizliyordu. Artık bildiriliyor.
- Kuzgun açıkken yeniden açılınca (bağlantısız da) açık pencere her durumda görünür olur ve öne gelir.

## [0.2.4] — 2026-12-11 (beta)

### Düzeltildi
- **Varsayılan tarayıcı sorusu her açılışta çıkıyordu:** yeni Windows 11 sürümleri seçimi `UserChoiceLatest\ProgId`
  alt anahtarında tutuyor ve eski `UserChoice` değeri önceki tarayıcıda kalabiliyor; Kuzgun artık en yeni kaydı okuyor.
- **Görev Yöneticisi'nde eski simge:** kurulum sonunda ve her yeni sürümün ilk açılışında Windows'a Kuzgun'un dosyası ve
  kısayollarının değiştiği bildirilir.

### Değişti
- **Tek tıkla güncelleme:** yeni sürüm bulununca üstte "Kuzgun x.y.z hazır" şeridi çıkar; **Kur ve yeniden başlat**
  ile indirilir, imzası doğrulanır, kurulur. Ayarlar'a gitmek gerekmez. Denetim açılıştan 8 saniye sonra yapılır.

## [0.2.3] — 2026-12-11 (beta)

### Eklendi
- **Tor kimlik koruması:** Tor modundaki alanlarda saat dilimi UTC, dil en-US, işlemci çekirdeği 4 olarak görünür;
  tarayıcı kimliğindeki "WebView2" izi silinir (sıradan Edge görünür). Ayarlar ilk istekten önce uygulanır,
  alan Tor'dan çıkınca geri alınır. Önceden Tor'dayken site saat diliminden ve dilden Türkiye'de olduğunu görebiliyordu.
- **Hata günlüğü:** `logs\kuzgun.log` (Ayarlar → Hata günlüğü). Ziyaret edilen adresler günlüğe yazılmaz.
- README'ye ekran görüntüleri.

### Değişti
- Kuzgun ilk açılışta **büyütülmüş (tam ekran pencere)** açılır; sonra son bırakılan hâli hatırlar (büyütülmüş ya da
  boyut + konum). Büyütülmüşken bile "geri al" son normal boyuta döner; kayıtlı konum artık bağlı olmayan bir ekrandaysa yok sayılır.
- Kurulum/güncelleme sonrası Windows simge önbelleği yenilenir (logo değişince kısayollar eski simgede kalmaz).
- Çok çalışma alanı varken kenar çubuğunun alt şeridi sığmıyorsa ağ rozeti ve düğmeler alt satıra geçer (rozet artık kesilmez).
- Bağımlılıklar: base64 0.23, rand 0.10, TypeScript 6; Dependabot küçük güncellemeleri gruplar.

## [0.2.2] — 2026-12-10 (beta)

### Eklendi
- **Varsayılan tarayıcı:** Kuzgun varsayılan değilse açılışta sorar; "Varsayılan yap" Kuzgun'u Windows'a tarayıcı olarak
  kaydeder ve Ayarlar → Varsayılan uygulamalar → Kuzgun sayfasını açar. Ayarlar → Genel'de durum ve düğme.
  Kaldırırken kayıt temizlenir (güncellemede korunur).
- **Bağlantıları açma:** Windows'tan gelen adresler ve `.html` dosyaları yeni sekmede açılır; Kuzgun zaten açıksa
  bağlantı açık pencereye iletilir (yeni pencere açılmaz).
- **Beta** etiketi (yeni sekme, ayarlar, README).
- Çalışma alanını yeniden adlandırma (alan adına çift tık) ve renk değiştirme (komut paleti).
- **Kullanım kılavuzu:** [docs/KULLANIM.md](docs/KULLANIM.md) — her özellik, kısayollar, tüm ayarlar, sorun giderme.

### Değişti
- **Yeni logo:** K harfinin üst kolu kalın gagalı bir kuzgun başı; siyah / krem. Uygulama simgeleri, kurulum
  görselleri, yeni sekme ve ayarlar sayfası güncellendi. Zeminsiz işaret: `docs/brand/kuzgun-mark.svg`.

## [0.2.1] — 2026-12-10

### Değişti
- **Kali artık ayrı bir sayfa değil, sayfanın sağına ya da altına yapışan bir panel** (`Ctrl+Shift+K`, kenar çubuğunda
  terminal düğmesi). Boyutlandırılabilir; kapatınca terminaller çalışmaya devam eder.
- Araç menüsü kompakt ve aranabilir; hedef aktif sekmeyi kendiliğinden izler.

### Eklendi
- **Kali'yi Kuzgun ağından geçirme** (Tor, Anti-DPI, WireGuard, proxy): proxy ortam değişkenleri + proxychains;
  WSL mirrored ağ modu kullanıcı onayıyla ayarlanır.
- Yerel yönlendirici aynı portta HTTP proxy (CONNECT ve düz HTTP) da konuşur.

## [0.2.0] — 2026-12-09
İlk herkese açık sürüm.

### Eklendi
- **Kali (WSL2) sayfası** (`Ctrl+Shift+K`): gömülü terminal (Kali, root, PowerShell, cmd), tek tıkla Kali kurulumu,
  hedefe göre doldurulan araç menüsü ve apt araç paketleri.
- **Otomatik güncelleme:** imzalı paketler, GitHub Releases; açılışta yalnızca bildirir, kurulum onayla.
- **Hızlı doğrudan mod** (`network.fast_direct`): doğrudan modda yerel proxy atlanır, QUIC/HTTP3 açık.
- Proxy'li modlarda alan başına çok portlu PAC: Chromium'un proxy başına 32 bağlantı sınırı kalktı.
- Tor modunda DuckDuckGo .onion araması (`search.tor_engine`).
- Ağ yolu çalışmazsa bildirim ve kırmızı ağ rozeti (ör. "Burp/ZAP açık mı?").
- Profil başına tek örnek koruması; `KUZGUN_PROFILE_DIR` ile yalıtılmış / taşınabilir profil.
- Logo, kurulum markası, kurulumda lisans sayfası; MPL-2.0 lisansı.

### Değişti
- Mod değişiminde ortam türü değişirse alanın tarayıcı süreçleri otomatik yeniden kurulur, sekmeler yeniden yüklenir.

## [0.1.0]
İlk geliştirme sürümü (yayımlanmadı): çekirdek tarayıcı, ağ ve gizlilik katmanı, siber araçlar, güç özellikleri.

[0.2.5]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.5
[0.2.4]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.4
[0.2.3]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.3
[0.2.2]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.2
[0.2.1]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.1
[0.2.0]: https://github.com/dagdelenemre/kuzgun/releases/tag/v0.2.0
