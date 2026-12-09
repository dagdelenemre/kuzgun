# Kuzgun — Tasarım Kararları

> "Kuzgun" bir kod adı. Değiştirmek istersen `src-tauri/tauri.conf.json` (`productName`, `identifier`) ve
> `package.json` yeterli.

## Hedefler
1. **Az kaynak**: hafif kabuk, agresif sekme uyutma, tembel (lazy) yükleme.
2. **Ultra özelleştirilebilir**: görsel ayar paneli + TOML config (canlı yeniden yükleme) + özel CSS temaları + JS eklenti API'si.
3. **Güzel arayüz**: varsayılan Cam/Mica stili, yuvarlak köşeler, yumuşak animasyonlar.
4. **Geliştirici + siber güvenlik odaklı** araçlar gömülü.
5. **Gizlilik**: Anti-DPI, Tor, WireGuard, parmak izi/sızıntı koruması; hepsi tek tıkla aç/kapa.

## Teknoloji
| Katman | Seçim | Neden |
|---|---|---|
| Motor | **WebView2** (Edge Chromium, sistemde hazır) | Chromium'u paketlemiyoruz → kurulum ~10 MB; `TrySuspend`, `MemoryUsageTargetLevel`, CDP, istek yakalama hazır |
| Kabuk | **Tauri 2 (Rust)** | Bellek güvenli, küçük, IPC izinleri (capabilities) ile güvenli |
| Gelişmiş API'ler | **webview2-com** | Tauri'nin sarmadığı WebView2 COM API'lerine doğrudan erişim |
| Arayüz | **Svelte 5 + TypeScript + Vite** | Çok küçük çalışma zamanı, derleme zamanında optimize |
| Reklam engelleme | **adblock-rust** (Brave'in motoru) | EasyList/uBlock listeleri, mikro-saniye eşleşme |
| Tor | **Arti** (Tor Projesi'nin Rust istemcisi) | Harici `tor.exe` gerekmez |
| WireGuard | **boringtun** (kullanıcı alanı) | Sistem VPN'i kurmadan sadece tarayıcı trafiği |
| Platform | Önce **Windows**, ileride Linux | Linux'ta motor WebKitGTK olur, CDP'ye bağlı özellikler kısıtlanır |

## Mimari (özet)

```
┌────────────────────── Pencere (Mica, çerçevesiz) ───────────────────────┐
│ Kabuk webview'i (Svelte): sekmeler, adres çubuğu, paneller, komut paleti │
│   ┌────────────── İçerik alanı ───────────────┐                          │
│   │ Sekme webview'leri (her biri ayrı WebView2,│  ← IPC erişimi YOK      │
│   │ çalışma alanı başına ayrı veri klasörü)    │                          │
│   └────────────────────────────────────────────┘                          │
└───────────────────────────────────────────────────────────────────────────┘
        │ Tauri IPC (yalnızca kabuk)
┌───────▼──────────────────────── Rust çekirdeği ───────────────────────────┐
│ Sekme yöneticisi · Uyutma zamanlayıcısı · Config izleyici (notify)        │
│ Yerel proxy yönlendirici (SOCKS5, çalışma alanı başına port)              │
│   └─ yukarı akış: Direkt | Anti-DPI | Tor | WireGuard | Harici (Burp/ZAP) │
│ Adblock motoru · Kayıt deposu (SQLite) · Şifreleme (DPAPI)                │
└───────────────────────────────────────────────────────────────────────────┘
```

### Önemli kararlar
- **Çalışma alanı = ayrı WebView2 veri klasörü.** Çerezler, önbellek ve oturum tamamen izole olur (pentest
  alanı kişisel hesaplarına dokunmaz). Bedeli: açık her alan için ayrı bir tarayıcı süreç grubu. Alanlar ancak açılınca
  oluşturulur, kullanılmayan alanlar uyutulur.
- **Tüm trafik yerel proxy'den geçer** (2. aşamadan itibaren). Her alanın webview'i `--proxy-server=socks5://127.0.0.1:<port>`
  ile başlar. Mod değişimi (Direkt → Tor → Anti-DPI → Burp) **webview yeniden başlamadan** Rust tarafında yapılır.
  DNS de proxy'de çözülür (DoH), böylece DNS sızıntısı olmaz.
- **İçerik webview'lerine IPC verilmez.** Web sayfaları Rust komutlarını çağıramaz. Kabuk yalnızca yerel
  `tauri://` kaynağından yüklenir.
- **Kabuk sayfanın üstüne nasıl çizer?** Sayfa ayrı bir yerel penceredir; HTML onun üstüne çizilemez ve WebView2
  saydamlığı kardeş pencereyi göstermez. Palet veya açılır liste gösterilirken sayfanın JPEG anlık görüntüsü
  (`CapturePreview`) alınır, içerik kutusuna konur ve yerel pencere geçici olarak gizlenir ("dondurma").
  Ayrı bir katman webview'ine göre bir web süreci daha az çalışır.
- **İç sayfalar** (`kuzgun:newtab`, `kuzgun:history`, `kuzgun:bookmarks`) kabukta çizilir, web süreci açmaz.
- **Sekme yaşam döngüsü:** aktif → arka plan (düşük bellek hedefi) → uyutulmuş (`TrySuspend`) → atılmış (webview yok edilir,
  yalnızca URL/başlık kalır). Süreler config'ten ayarlanır.

- **Bağlantı kesme anahtarı:** seçilen yol (Tor/WireGuard/Proxy) çalışmıyorsa bağlantı reddedilir; doğrudan bağlantıya
  asla sessizce düşülmez. Mod değişince alanın açık bağlantıları kesilir.

### Dürüst sınırlar
- **Tor modu IP'ni gizler ama Tor Browser'ın anonimliğini sağlamaz.** Chromium parmak izi Tor Browser'ınki gibi
  tek tipleştirilemez. Ciddi anonimlik gereken durumda Tor Browser kullan.
- **Yerel SOCKS portları** yalnızca 127.0.0.1'e açıktır, ama aynı bilgisayardaki başka bir program da bunlara bağlanabilir
  (Chromium SOCKS5 parola doğrulamasını desteklemiyor).
- **Kozmetik filtreleme** yalnızca siteye özel kuralları uygular; genel gizleme ve uBlock "scriptlet"leri henüz yok
  (ör. YouTube reklamları için gerekenler).
- **Chrome eklentileri:** WebView2 yalnızca paketlenmemiş eklentileri destekler (Web Store'dan doğrudan kurulamaz),
  bazı API'ler eksiktir.
- **Şifreler içe aktarılamaz:** WebView2'nin şifre deposuna dışarıdan yazan bir API yok. Bitwarden veya KeePassXC
  gibi bir şifre yöneticisi (eklentisiyle, 4. aşama) önerilir.

## Yol haritası
### 1. Aşama — Çekirdek
- [x] Mica pencere, özel başlık çubuğu
- [x] Sekmeler: aç/kapa/geç/sürükle, başlık/favicon/yükleniyor durumu, yeni pencere istekleri → yeni sekme
- [x] Yerleşim: dikey ↔ yatay (ayardan), kenar çubuğu genişliği, sağ/sol
- [x] Adres çubuğu: URL/arama algılama, geri/ileri/yenile
- [x] Çalışma alanları (izole veri klasörü, renk, simge)
- [x] Komut paleti (Ctrl+K), yeniden atanabilir kısayollar
- [x] TOML config + canlı yeniden yükleme, CSS temaları, TR/EN dil dosyaları
- [x] Sekme uyutma / atma, oturum geri yükleme
- [x] Geçmiş + yer imleri (SQLite), Brave'den içe aktarma (yer imleri + geçmiş)
- [x] Komut paleti ve adres önerileri sayfanın üstünde (sayfanın anlık görüntüsü ile)
- [x] window.open açıcı ilişkisi korunur (OAuth açılır pencereleri çalışır)

### 2. Aşama — Gizlilik
- [x] Yerel proxy yönlendirici (SOCKS5, alan başına port) + DoH çözücü
- [x] Anti-DPI (ClientHello TLS kaydı + TCP segmenti bölme, HTTP Host bölme)
- [x] Tor (Arti), .onion desteği, alan başına devre yalıtımı, yeni kimlik
- [x] WireGuard (.conf, boringtun + smoltcp, DNS tünelden) — gerçek sunucuyla henüz denenmedi
- [x] Adblock (adblock-rust, 4 günde bir liste güncelleme, site istisnası, kozmetik gizleme)
- [x] WebRTC sızıntı engeli, yerel DNS kapalı, katı izleyici önleme, Canvas/WebGL/ses gürültüsü
  (Referer: Chromium zaten siteler arası istekte yalnızca kaynağı gönderir)
- [x] Yerel veri şifreleme (DPAPI), geçici alanlar, geçmiş saklama süresi

### 3. Aşama — Siber araçlar
- [x] İstek/yanıt denetçisi (CDP Network) + başlık kuralları + tekrarla (alanın ağ yolundan)
- [x] Alan başına harici proxy (Burp/ZAP) + proxy sertifikasına alan bazlı güven, sertifika görüntüleyici
- [x] Çerez (HttpOnly dahil)/localStorage/sessionStorage editörü, JSON dışa/içe aktarma, JWT çözücü
- [x] Kodçözücü paneli (zincirlenebilir tarif, otomatik öneri, sağ tık → kodçözücüye gönder)

### 4. Aşama — Güç özellikleri
- [x] Bölünmüş görünüm (2–4 sayfa; yan yana / üst üste / ızgara; tıklanan bölme aktif olur)
- [x] Kullanıcı betikleri (site başına JS/CSS, Tampermonkey başlıkları, kaydedince yeniden yükleme)
- [x] JS modül API'si (komutlar, araç paneli sekmeleri, sekmeler, CDP, depo, bildirim) — docs/MODULLER.md
- [x] Görsel ayarlar sayfası (kuzgun:settings, canlı önizleme, kısayol düzenleyici)
- [x] Paketlenmemiş Chrome eklentisi yükleme (alan profillerine otomatik kurulum, açılır sayfayı sekmede açma)
