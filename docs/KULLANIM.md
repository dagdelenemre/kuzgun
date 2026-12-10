# Kuzgun kullanım kılavuzu

> **Beta:** Kuzgun henüz beta aşamasında. Günlük kullanıma uygun ama hatalarla karşılaşabilirsin; lütfen
> [GitHub'da bildir](https://github.com/dagdelenemre/kuzgun/issues/new/choose). Güvenlik açıklarını gizli bildir: [SECURITY.md](../SECURITY.md).

Bu kılavuz Kuzgun'un her özelliğinin ne işe yaradığını ve nasıl kullanıldığını anlatır. Hızlı başlangıç için ilk üç bölüm yeterli.

**İçindekiler**

1. [Kurulum ve güncelleme](#1-kurulum-ve-güncelleme)
2. [Varsayılan tarayıcı yapmak](#2-varsayılan-tarayıcı-yapmak)
3. [Arayüz turu](#3-arayüz-turu)
4. [Sekmeler](#4-sekmeler)
5. [Adres çubuğu ve arama kısayolları](#5-adres-çubuğu-ve-arama-kısayolları)
6. [Komut paleti](#6-komut-paleti)
7. [Çalışma alanları](#7-çalışma-alanları)
8. [Bölünmüş görünüm](#8-bölünmüş-görünüm)
9. [Ağ modları: Doğrudan, Anti-DPI, Tor, WireGuard, Proxy](#9-ağ-modları)
10. [Gizlilik ve engelleme](#10-gizlilik-ve-engelleme)
11. [Siber araçlar paneli](#11-siber-araçlar-paneli)
12. [Kali terminal paneli](#12-kali-terminal-paneli)
13. [Geçmiş, yer imleri ve Brave'den içe aktarma](#13-geçmiş-yer-imleri-ve-braveden-içe-aktarma)
14. [Özelleştirme: ayarlar, temalar, kısayollar](#14-özelleştirme)
15. [Chrome eklentileri, kullanıcı betikleri, modüller](#15-chrome-eklentileri-kullanıcı-betikleri-modüller)
16. [Performans: sekme uyutma](#16-performans-sekme-uyutma)
17. [Dosyalar ve klasörler](#17-dosyalar-ve-klasörler)
18. [Tüm klavye kısayolları](#18-tüm-klavye-kısayolları)
19. [config.toml başvurusu](#19-configtoml-başvurusu)
20. [Sorun giderme](#20-sorun-giderme)
21. [Sık sorulanlar](#21-sık-sorulanlar)

---

## 1. Kurulum ve güncelleme

**Gereksinim:** Windows 10 ya da Windows 11 (64 bit). Kuzgun, Windows'ta hazır gelen WebView2 motorunu kullanır; Windows 11'de ek
bir şey kurman gerekmez.

**Kurulum:**
1. [Son sürüm sayfasından](https://github.com/dagdelenemre/kuzgun/releases/latest) `Kuzgun_x.y.z_x64-setup.exe` dosyasını indir.
2. Çalıştır, dili seç, lisansı onayla, kur. Yönetici izni gerekmez; Kuzgun kullanıcı klasörüne kurulur.
3. Windows "Windows bilgisayarınızı korudu" derse: **Ek bilgi → Yine de çalıştır**. Nedeni [Sorun giderme](#windows-bilgisayarınızı-korudu--smartscreen-uyarısı)'de.

**Güncelleme:** Kuzgun açılıştan birkaç saniye sonra yeni sürüm olup olmadığına bakar; varsa üstte
"Kuzgun x.y.z hazır" şeridi çıkar. **Kur ve yeniden başlat**'a bas: indirilir, imzası doğrulanır, kurulur ve Kuzgun yeniden açılır.
**Sonra** dersen şerit kapanır; aynı işlem Ayarlar → Genel → Güncellemeler'den de yapılır.
Sekmelerin korunur. Elle denetlemek için aynı yerde **Şimdi denetle**. Paketler imzalıdır; imzası tutmayan güncelleme kurulmaz.

**Kaldırma:** Windows Ayarlar → Uygulamalar → Kuzgun → Kaldır. Kaldırıcı "verileri de sil" seçeneği sunar (geçmiş, yer imleri,
ayarlar). Varsayılan tarayıcı kaydı da temizlenir.

## 2. Varsayılan tarayıcı yapmak

Kuzgun varsayılan tarayıcın değilse açılıştan birkaç saniye sonra üstte bir şerit çıkar:

- **Varsayılan yap** → Kuzgun kendini Windows'a tarayıcı olarak kaydeder ve **Windows Ayarlar → Varsayılan uygulamalar → Kuzgun**
  sayfasını açar. Orada en üstteki **Varsayılan olarak ayarla** düğmesine bas. Kuzgun bunu fark eder ve "artık varsayılan
  tarayıcın" der.
- **Şimdi değil** → bu açılışta bir daha sormaz.
- **Bir daha sorma** → hiç sormaz (Ayarlar → Genel → "Varsayılan değilsem açılışta sor" ile geri açılır).

Aynı işlem her zaman **Ayarlar → Genel → Varsayılan tarayıcı → Varsayılan yap** ile yapılabilir.

> Windows 10/11, programların kendilerini sessizce varsayılan yapmasına izin vermez; son tıklamayı her tarayıcıda olduğu gibi
> sen yaparsın.

Varsayılan olduktan sonra: e-postadaki, Discord'daki, başka programlardaki bağlantılar ve çift tıklanan `.html`, `.htm`, `.xhtml`,
`.svg` dosyaları Kuzgun'da açılır. Kuzgun zaten açıksa yeni bir pencere açılmaz, bağlantı **açık pencerede yeni sekme** olarak gelir.

## 3. Arayüz turu

```
┌──────────────┬──────────────────────────────────────────────┐
│ ← → ⟳   ⌘    │  (pencere başlığı)                    ─ □ ✕  │
│ [adres çubuğu]│ ┌──────────────────────────────────────────┐│
│ ● Alan adı   │ │                                          ││
│ + Yeni sekme │ │              sayfa                       ││
│ ▣ Sekme 1    │ │                                          ││
│ ▣ Sekme 2    │ └──────────────────────────────────────────┘│
│ ...          │                                              │
│ ◉ ＋  [Doğrudan] [▤] [⚙]                                    │
└──────────────┴──────────────────────────────────────────────┘
```

- **Kenar çubuğu** (dikey sekme modunda): gezinme düğmeleri, komut paleti (⌘), adres çubuğu, çalışma alanının adı, sekmeler.
- **Alt şerit:** çalışma alanı noktaları (tıkla = geç, ＋ = yeni alan), **ağ rozeti** (alanın ağ modu; tıkla = değiştir),
  **terminal** düğmesi (Kali paneli), **ayarlar** (⚙).
- **Yatay sekme modu:** sekmeler üstte, adres çubuğu altında bir araç çubuğunda. `Ctrl+K` → "Dikey / yatay sekmeler".
- `Ctrl+B` kenar çubuğunu gizler/gösterir (tam ekran okuma).
- **Pencere:** Kuzgun ilk açılışta ekranı kaplayan büyütülmüş pencereyle açılır; sonra kapattığın hâli hatırlar
  (büyütülmüş ya da son boyut ve konum).

## 4. Sekmeler

| İş | Nasıl |
|---|---|
| Yeni sekme | `Ctrl+T` ya da kenar çubuğunda **+ Yeni sekme** |
| Kapat / geri aç | `Ctrl+W` / `Ctrl+Shift+T` (son 30 kapatılan hatırlanır) |
| Sekmeler arası | `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+1…8`, `Ctrl+9` (son sekme) |
| Sırala | Sürükle-bırak |
| Sabitle | `Ctrl+K` → "Sekmeyi sabitle / çöz" (sabitlenmiş sekmeler en üstte küçük simge olarak durur) |
| Çoğalt / sessize al | `Ctrl+Shift+D` / `Ctrl+Shift+M` |
| Yakınlaştır | `Ctrl+K` → Yakınlaştır / Uzaklaştır / Sıfırla (ya da `Ctrl` + fare tekerleği) |
| Bağlantıyı yeni sekmede | `Ctrl` + tık ya da orta tık |

**Yeni sekme sayfası** saat, selamlama, arama kutusu ve kısayol kutucuklarını gösterir. Kutucuklar `config.toml` → `[newtab] shortcuts`.
Sayfa kabukta çizilir; hiçbir web süreci açmaz, bellek harcamaz.

## 5. Adres çubuğu ve arama kısayolları

- `Ctrl+L`, `Alt+D` ya da `F6` adres çubuğuna gider. Yazarken geçmişten, yer imlerinden ve açık sekmelerden öneriler çıkar.
- Adres değilse **arama motorunda** aranır (Ayarlar → Genel → Arama motoru: DuckDuckGo, Brave Search, Startpage, Google, Bing ya da kendi adresin).
- **Arama kısayolları:** `anahtar sorgu` yaz.

| Yaz | Gider |
|---|---|
| `g tauri` | Google |
| `ddg …`, `b …` | DuckDuckGo, Brave Search |
| `gh tauri` | GitHub depoları |
| `yt …`, `w …` | YouTube, Vikipedi (TR) |
| `mdn fetch`, `rs serde`, `npm vite`, `so …` | MDN, docs.rs, npm, Stack Overflow |
| `cve 2024-3094`, `nvd …`, `edb …` | CVE kaydı, NVD, Exploit-DB |
| `shodan apache`, `crt example.com`, `vt <hash>`, `gtfo vim` | Shodan, crt.sh sertifikaları, VirusTotal, GTFOBins |

Kendi kısayolunu eklemek: `config.toml` → `[search.shortcuts]` altına `kisa = "https://site/arama?q={}"`.

- **Kalkan simgesi** (adres çubuğunda): bu sayfada engellenen reklam/izleyici sayısı. Tıklayınca engelleyiciyi **bu sitede** kapatır/açar.
- **Kilit simgesi**: bağlantı HTTPS mi; ayrıntı için Araçlar → Sertifika.

## 6. Komut paleti

`Ctrl+K` (ya da `Ctrl+Shift+P`) her şeye tek yerden ulaşmanı sağlar. Yazmaya başla:

- **Açık sekmeler** → seçince o sekmeye geçer.
- **Komutlar** → aşağıdaki kısayol tablosundaki her eylem + kısayolu olmayanlar: "Ağ: Tor", "Bu alanı geçici yap",
  "Yanına böl: …", "Tema: …", "Dil: English", "Engelleme listelerini güncelle", "Sekmeyi uyut" vb.
- **Geçmiş ve yer imleri** → eşleşen sayfalar.
- **Adres ya da arama** → Enter ile açılır.

`↑ ↓` ile seç, `Enter` ile çalıştır, `Esc` ile kapat.

## 7. Çalışma alanları

Her çalışma alanı **ayrı bir tarayıcı profilidir**: çerezleri, girişleri, önbelleği, eklentileri ve **ağ modu** birbirinden
tamamen bağımsızdır. Örnek kullanım: "Kişisel" (doğrudan), "Pentest" (Burp'e bağlı), "Anonim" (Tor).

| İş | Nasıl |
|---|---|
| Yeni alan | Alt şeritte **＋** ya da `Ctrl+Shift+N` |
| Geç | Alt şeritteki noktalar, `Ctrl+Alt+1…5`, `Ctrl+Alt+↑/↓` |
| Yeniden adlandır | Kenar çubuğunda sekmelerin üstündeki alan adına **çift tıkla**, yaz, `Enter` |
| Renk | `Ctrl+K` → "Çalışma alanının rengini değiştir" (her seferinde sonraki renk) |
| Sil | `Ctrl+K` → "Çalışma alanını sil" |
| Geçici yap | `Ctrl+K` → "Bu alanı geçici yap": geçmiş tutulmaz, sekmeler hatırlanmaz, çerez ve önbellek her açılışta silinir |

## 8. Bölünmüş görünüm

Birden fazla sekmeyi yan yana gör (en fazla 4):

- `Ctrl+Alt+S`: sonraki sekmeyi yanına ekler. `Ctrl+K` → "Yanına böl: <sekme>": istediğin sekmeyi ekler.
- Düzen: `Ctrl+K` → "Bölme düzeni: yan yana / üst üste / ızgara".
- Tıkladığın bölme aktif sekme olur (adres çubuğu ona bakar). `Ctrl+K` → "Bu sekmeyi bölünmüş görünümden çıkar".
- `Ctrl+Alt+W`: bölünmüş görünümü kapatır.

## 9. Ağ modları

Ağ modu **çalışma alanı başına** seçilir: alt şeritteki rozete tıkla ya da `Ctrl+K` → "Ağ: …". Değişiklik anında uygulanır;
tarayıcıyı yeniden başlatman gerekmez. **Seçilen yol çalışmazsa sayfa açılmaz, asla sessizce doğrudan bağlantıya düşülmez**
(rozet kırmızı yanar ve nedenini söyleyen bir bildirim çıkar).

### Doğrudan
Normal bağlantı, en hızlısı. Varsayılan olarak (`fast_direct = true`) Kuzgun'un yerel proxy'si atlanır; Chromium'un kendi ağ
yığını, HTTP/3 ve QUIC kullanılır. DNS'i Windows çözer: gizlilik için **Windows Ayarlar → Ağ ve İnternet → Ethernet/Wi-Fi →
DNS sunucusu ataması → Şifreli (DNS over HTTPS)** aç. Ya da Ayarlar → Ağ → "Hızlı doğrudan bağlantı"yı kapat; o zaman DNS
Kuzgun'un kendi şifreli DoH'u ile çözülür (biraz daha yavaş).

### Anti-DPI
Engellenen sitelere erişim içindir (ISS'nin SNI tabanlı engellemesi). Kuzgun, TLS el sıkışmasının ilk paketini alan adının ortasından
böler; engelleyici cihaz alan adını okuyamaz. DNS her zaman şifreli (DoH) çözülür. Yöntem: Ayarlar → Ağ → Anti-DPI yöntemi
(`tlsrec+split` en etkilisi; bir site açılmazsa `tlsrec` ya da `split` dene). VPN değildir: IP adresin değişmez.

### Tor
Kuzgun'un içinde gömülü bir Tor istemcisi (Arti) çalışır; ayrıca Tor kurman gerekmez. İlk açılışta ağa bağlanması 5-30 saniye
sürer (rozet yüzdeyle gösterir).
- `.onion` adresleri doğrudan açılır.
- Aramalar DuckDuckGo'nun .onion adresine gider: trafik Tor ağından hiç çıkmaz, "robot musun" ekranı çıkmaz.
- `Ctrl+Shift+U`: **yeni kimlik** (yeni devre, yeni çıkış IP'si).
- Her çalışma alanı ayrı devre kullanır; alanlar Tor'da birbirine bağlanamaz.
- **Yavaşlık normaldir:** trafik dünyanın üç farklı yerindeki sunucudan geçer.
- **Kimlik koruması:** Tor alanındaki sekmelerde saat dilimi UTC, dil `en-US`, işlemci çekirdeği 4 görünür ve tarayıcı
  kendini sıradan Edge olarak tanıtır (Tor Browser'ın yaptığı gibi). Böylece siteler saat diliminden ya da dilinden
  nerede olduğunu çıkaramaz. Alan Tor'dan çıkınca normal değerler geri gelir.
- **Sınır:** IP adresini ve konumunu gizler ama Tor Browser'ın anonimliğini vermez: ekran boyutu ve Chromium'a özgü
  bazı özellikler hâlâ ayırt edici olabilir. Hayati anonimlik gerekiyorsa Tor Browser kullan.
- Kuzgun'un kendi güncelleme denetimi ve engelleme listesi indirmeleri Tor'dan değil doğrudan gider (gezintinle ilgisi yoktur).

### WireGuard
Kendi VPN'in ya da bir VPN sağlayıcısının WireGuard yapılandırması ile tünel. Ayarlar → Ağ → WireGuard yapılandırması: `.conf`
dosyasının tam yolu (ör. `C:\Users\sen\vpn\wg0.conf`). Tünel yalnızca Kuzgun'un içinde çalışır; sistemin geri kalanı etkilenmez,
yönetici izni ya da sürücü gerekmez. DNS de tünelden gider.

### Proxy (Burp Suite / OWASP ZAP / SOCKS)
Trafiği bir dış proxy'ye gönderir: varsayılan `http://127.0.0.1:8080` (Burp ve ZAP'ın varsayılanı). `socks5://host:port` de olur.
- **Burp/ZAP açık olmalı.** Değilse sayfalar açılmaz ve "Proxy'ye bağlanılamadı. Burp/ZAP açık mı?" bildirimi çıkar.
- Alana özel proxy adresi ve **Burp sertifikasına güven**: Araçlar paneli (`Ctrl+Shift+E`) → Kurallar.
  "Sertifikasını kabul et" işaretliyken o alanda Burp'ün TLS sertifikası kabul edilir; Burp CA'sını Windows'a kurmana gerek kalmaz.
  Diğer alanlarda sertifika uyarıları aynen kalır.

**Burp ile hızlı kurulum:** Burp'ü aç → Kuzgun'da yeni bir alan aç (`Ctrl+Shift+N`) → `Ctrl+Shift+E` → Kurallar →
proxy `http://127.0.0.1:8080`, "sertifikasını kabul et" ✓ → "Bu alanı Proxy moduna al". Burp → Proxy → HTTP history'de istekler görünür.

## 10. Gizlilik ve engelleme

Ayarlar → Gizlilik:

| Ayar | Ne yapar |
|---|---|
| Reklam/izleyici engelleme | Brave'in motoru + EasyList, EasyPrivacy, uBlock listeleri. Listeler 4 günden eskiyse açılışta kendiliğinden güncellenir; elle: `Ctrl+K` → "Engelleme listelerini güncelle". Site bazında kapatmak: adres çubuğundaki kalkan |
| İzleyici önleme | WebView2'nin yerleşik izleme önlemesi (`strict` varsayılan; bir site bozulursa `balanced`) |
| Parmak izi gürültüsü | Canvas / WebGL / ses okumalarına site başına sabit, küçük gürültü; ekran kartı adı genel bir adla değişir |
| WebRTC sızıntısı | Proxy'li modlarda WebRTC'nin proxy dışından gerçek IP'ni sızdırmasını engeller |
| Yerel veri şifreleme | Geçmiş, yer imleri ve oturum diskte Windows DPAPI ile şifreli; başka bir Windows kullanıcısı ya da bilgisayar okuyamaz |
| Geçmişi otomatik sil | `history_days`: bu günden eski geçmiş silinir (0 = süresiz) |
| Şifre kaydetme / otomatik doldurma | WebView2'nin yerleşik özelliği; Ayarlar → Genel |

Hiçbir telemetri, kullanım istatistiği ya da "eve telefon" yoktur. Kuzgun'un kendiliğinden yaptığı tek bağlantılar:
engelleme listesi güncellemesi, güncelleme denetimi (kapatılabilir) ve senin seçtiğin ağ modu (DoH, Tor dizini).

## 11. Siber araçlar paneli

`Ctrl+Shift+E` sağda araç panelini açar (genişliği kenarından sürüklenir). Panel kapalıyken hiçbir yük getirmez.

| Panel | Nasıl kullanılır |
|---|---|
| **Ağ** | Aktif sekmenin tüm istekleri. Üstteki kutuyla süz, türe göre filtrele (XHR, JS, CSS, resim…). Bir isteğe tıkla: ham istek/yanıt başlıkları (çerezler dahil), gövde, zamanlama. **cURL kopyala**, **Tekrarla'ya gönder** |
| **Tekrarla** (Repeater) | İsteği düzenle (yöntem, adres, başlıklar, gövde) → Gönder. İstek **alanın ağ yolundan** gider (Tor/Burp/Anti-DPI). "Geçersiz TLS'yi kabul et" seçeneği var |
| **Depolama** | Çerezler (HttpOnly dahil), localStorage, sessionStorage: değeri tıklayıp düzenle, sil, yeni ekle. Tümünü JSON olarak kopyala / içe aktar. JWT değerleri tanınır ve çözülür |
| **Sertifika** | TLS sürümü, şifre takımı, konu/veren/SAN, geçerlilik tarihleri, zincirin tamamı için SHA-256/SHA-1 parmak izi, PEM kopyalama |
| **Kodçözücü** | Base64, URL, HTML, Hex, Unicode, JWT, MD5/SHA, JSON biçimleme, Unix zamanı… İşlemleri **zincirle** (ör. URL-çöz → Base64-çöz → JSON). Girdiye göre öneri yapar. Sayfada metin seç → sağ tık → "Kodçözücüye gönder". `Ctrl+Shift+Y` doğrudan açar |
| **Kurallar** | Alana özel dış proxy ve sertifika güveni (bkz. [Proxy](#proxy-burp-suite--owasp-zap--socks)); **başlık kuralları**: bir site için istek başlığı ekle/değiştir/sil (ör. `X-Forwarded-For: 127.0.0.1` koy, `Referer` sil) |
| **Betikler** | Kullanıcı betikleri ve stilleri; "bu siteye betik/stil" şablonu açar (bkz. [15](#15-chrome-eklentileri-kullanıcı-betikleri-modüller)) |

Chrome geliştirici araçları da her zaman var: `F12` ya da `Ctrl+Shift+I`.

## 12. Kali terminal paneli

`Ctrl+Shift+K` (ya da alt şeritteki terminal düğmesi) sayfanın **sağına ya da altına** yapışan bir terminal paneli açar.
Windows'un WSL2 altyapısı üzerindeki gerçek bir Kali Linux'a bağlanır. VirtualBox/VMware gerekmez: WSL2 arka planda görünmez,
hafif bir çekirdek çalıştırır, 1-2 saniyede açılır.

**İlk kurulum:**
1. `Ctrl+Shift+K` → panelde **Kali'yi kur**.
2. Kurulum panelin terminalinde ilerler. Windows yönetici izni isterse "Evet". WSL ilk kez etkinleşiyorsa bilgisayarı bir kez
   yeniden başlatman istenebilir; sonra paneli açıp **Kali'yi kur**'a tekrar bas.
3. Sonunda **kullanıcı adı ve parola** sorulur (parola yazarken ekranda görünmez, normal). `sudo` için bu parolayı kullanırsın.
4. Kali başta neredeyse boştur: **Araçlar → Araç paketleri → Standart Kali** (birkaç GB) ya da daha küçük **Web**, **Keşif** paketleri.

**Panel:**
- **Üst satır:** terminal sekmeleri, **+** (Kali, Kali root, PowerShell, cmd), **Doğrudan / Kuzgun ağı** düğmesi, sağa/alta taşı, kapat.
  Panel kapanınca terminaller çalışmaya devam eder. Kenarından sürükleyerek boyutlanır.
- **Hedef:** aktif sekmenin sitesi kendiliğinden hedef olur. Tıklayıp elle değiştir; ↻ ile yeniden sekmeyi izler.
- **Araçlar:** aranabilir liste (nmap, whois, dig, whatweb, subfinder, amass, sslscan, nikto, gobuster, ffuf, sqlmap, wpscan,
  nuclei, hydra, john, hashcat, searchsploit, msfconsole…). Seçince komut hedefle doldurulup terminale **yazılır**;
  kontrol et, gerekirse düzelt, **Enter'a sen bas**. Hedef kabuk için tırnaklanır: adresteki `;` ya da `$()` komut olarak çalışmaz.
- **Arayüzlü araçlar** (Burp Suite, ZAP, Wireshark) Windows 11'in WSLg'si sayesinde ayrı pencerede açılır.
  Tam Kali masaüstü: önce **Masaüstü (Win-KeX)** paketini kur, sonra **Kali masaüstü**.
- Kopyala / yapıştır: `Ctrl+Shift+C` / `Ctrl+Shift+V`. Terminaldeyken `Ctrl+W`, `Ctrl+R` gibi tuşlar Kuzgun'a değil kabuğa gider.

**Kali'yi Kuzgun ağından geçirmek:** normalde Kuzgun'un ağ modları yalnızca tarayıcı sekmelerine uygulanır; Kali doğrudan çıkar.
**Kuzgun ağı** düğmesi açıkken yeni Kali terminalleri o alanın modundan (Tor, Anti-DPI, WireGuard, Burp) çıkar:
- curl, wget, apt, Python ve Go araçları (`http_proxy`/`ALL_PROXY` ayarlı gelir) otomatik geçer.
- Diğerleri `proxychains4` ile sarılır (araç menüsü bunu kendisi yapar; önce **Araç paketleri → proxychains**'i kur).
  nmap bu modda `-sT -Pn` ile çalışır.
- **Ham paketler (`nmap -sS`, ping, UDP, traceroute) hiçbir proxy'den geçemez**; bunlar doğrudan gider ya da çalışmaz.
- İlk açışta WSL'in **mirrored** ağ moduna geçmesi için onayın istenir: `%USERPROFILE%\.wslconfig` güncellenir
  (eskisi `.wslconfig.kuzgun-yedek` olarak saklanır) ve WSL yeniden başlar. Windows 11 22H2+ gerekir.

**Yerel ağı taramak:** WSL2 varsayılan olarak NAT arkasındadır. Mirrored modda Kali, ev/ofis ağını doğrudan görür.

> Bu araçları yalnızca sahibi olduğun ya da yazılı test izni aldığın sistemlerde kullan. Pratik için HackTheBox, TryHackMe ya da
> kendi kurduğun DVWA / Juice Shop iyi hedeflerdir.

## 13. Geçmiş, yer imleri ve Brave'den içe aktarma

- **Geçmiş** `Ctrl+H`: ara, tek tek sil, tümünü temizle. Gün başlıklarıyla gruplanır.
- **Yer imleri** `Ctrl+D` ekle/kaldır, `Ctrl+Shift+O` liste.
- **Brave'den içe aktar:** Geçmiş ya da Yer imleri sayfasındaki **Brave'den içe aktar** düğmesi; birden fazla Brave profilin
  varsa hangisi olduğunu seç. Brave açıkken de çalışır. Şifreler aktarılmaz.

## 14. Özelleştirme

**Ayarlar** (`Ctrl+,`) görsel bir panel: her değişiklik anında uygulanır ve `config.toml`'a yazılır (dosyadaki yorumlar korunur).

| Bölüm | İçerik |
|---|---|
| Görünüm | Tema (glass, terminal, minimal, kendi temaların), vurgu rengi, pencere arka planı (Mica, Acrylic, Tabbed, yok), köşe yuvarlaklığı, yazı tipi ve boyutu, yoğunluk, animasyonlar |
| Yerleşim | Dikey/yatay sekmeler, kenar çubuğu solda/sağda ve genişliği, sayfa kenar boşluğu, gezinme düğmeleri, adres çubuğu |
| Genel | Dil (Türkçe/English), arama motoru, ana sayfa, oturumu geri yükleme, varsayılan tarayıcı, şifre kaydetme, otomatik doldurma, saat, **güncellemeler** |
| Performans | Sekme uyutma ve bellekten atma süreleri |
| Ağ | Yeni alanların ağ modu, hızlı doğrudan, DoH ve sunucuları, Anti-DPI yöntemi, dış proxy, WireGuard dosyası |
| Gizlilik | Bkz. [10](#10-gizlilik-ve-engelleme) |
| Eklentiler / Modüller | Bkz. [15](#15-chrome-eklentileri-kullanıcı-betikleri-modüller) |
| Kısayollar | Her eylemin kısayolu: **Değiştir**'e bas, yeni tuşlara bas. **Kaldır** kısayolu siler |

**config.toml:** Ayarlar'daki **config.toml** düğmesi dosyayı açar. Kaydettiğin an uygulanır. Silinen anahtarlar varsayılana döner.
Tüm anahtarlar: [19](#19-configtoml-başvurusu).

**Temalar:** `%APPDATA%\dev.kuzgun.browser\themes\<ad>.css` dosyası oluştur → Ayarlar → Görünüm'de `<ad>` olarak çıkar.
Kaydettiğin an uygulanır. Değişkenler ve örnekler: [TEMALAR.md](TEMALAR.md). Küçük dokunuşlar için `appearance.custom_css`.

## 15. Chrome eklentileri, kullanıcı betikleri, modüller

**Chrome eklentileri (paketlenmemiş):** eklentinin `manifest.json` içeren klasörünü indir/çıkar → Ayarlar → Chrome eklentileri →
klasör yolunu ekle. Her çalışma alanının profiline kurulur. WebView2 eklenti araç çubuğu göstermez; eklentinin açılır penceresi
ya da seçenekler sayfası listede **Aç** ile sekmede açılır. Mağazadan (.crx) doğrudan kurulum yoktur.

**Kullanıcı betikleri ve stilleri** (Tampermonkey/Stylus benzeri): `%APPDATA%\dev.kuzgun.browser\scripts\` klasörüne
`ad.user.js` ya da `ad.user.css`. Desteklenen başlıklar: `@name`, `@match`, `@exclude`, `@run-at document-start|document-end|document-idle`, `@noframes`.

```js
// ==UserScript==
// @name   Örnek
// @match  *://*.example.com/*
// @run-at document-end
// ==/UserScript==
document.title = "Merhaba " + document.title;
```

Kaydettiğin an geçerli olur (sayfayı yenile). Araçlar → Betikler → "bu siteye betik/stil" şablonla dosyayı oluşturur.

**Modüller (JS API):** Kuzgun'un kendi arayüzüne komut ve panel ekleyen ES modülleri: `%APPDATA%\dev.kuzgun.browser\plugins\<ad>\plugin.js`.
Örnek modül ilk açılışta oluşturulur. Etkinleştirmek: Ayarlar → Modüller ya da `[plugins] enabled = ["ad"]`.
**Modüller tarayıcının tüm yetkileriyle çalışır; yalnızca güvendiğin kodu etkinleştir.** API: [MODULLER.md](MODULLER.md).

## 16. Performans: sekme uyutma

- Arka plandaki bir sekme **5 dakika** sonra uyutulur: işlemci kullanımı ~0, sayfa bellekte kalır, tıklayınca anında döner.
- **30 dakika** sonra bellekten tamamen atılır: tıklayınca yeniden yüklenir (sekme listede kalır).
- Ses çalan sekmeler uyutulmaz. Elle uyutmak: `Ctrl+K` → "Sekmeyi uyut".
- Süreler: Ayarlar → Performans (0 = kapalı).

## 17. Dosyalar ve klasörler

| Ne | Nerede |
|---|---|
| Ayarlar, temalar, betikler, modüller | `%APPDATA%\dev.kuzgun.browser\` (`config.toml`, `themes\`, `scripts\`, `plugins\`) |
| Geçmiş, yer imleri, oturum, profiller | `%LOCALAPPDATA%\dev.kuzgun.browser\` (`kuzgun.db.enc`, `session.json.enc`, `workspaces\`, `adblock\`, `tor\`) |
| Program | `%LOCALAPPDATA%\Kuzgun\` |

Ayarlar → **Veri klasörünü aç** düğmesi ikincisini açar.

**Taşınabilir / ayrı profil:** `KUZGUN_PROFILE_DIR` ortam değişkeni ayarlanırsa (ör. `D:\KuzgunProfil`) tüm ayar ve veriler o
klasörde tutulur. USB'den kullanım ya da test için idealdir. Aynı profille ikinci bir Kuzgun açılmaz, açık olan öne gelir.

```powershell
$env:KUZGUN_PROFILE_DIR = "D:\KuzgunProfil"; & "$env:LOCALAPPDATA\Kuzgun\kuzgun.exe"
```

## 18. Tüm klavye kısayolları

| Kısayol | Eylem | | Kısayol | Eylem |
|---|---|---|---|---|
| `Ctrl+T` | Yeni sekme | | `Ctrl+K`, `Ctrl+Shift+P` | Komut paleti |
| `Ctrl+W`, `Ctrl+F4` | Sekmeyi kapat | | `Ctrl+L`, `Alt+D`, `F6` | Adres çubuğu |
| `Ctrl+Shift+T` | Kapatılanı geri aç | | `Ctrl+B` | Kenar çubuğu |
| `Ctrl+Tab`, `Ctrl+PgDn` | Sonraki sekme | | `Ctrl+Alt+1…5` | Çalışma alanı 1…5 |
| `Ctrl+Shift+Tab`, `Ctrl+PgUp` | Önceki sekme | | `Ctrl+Alt+↑ / ↓` | Önceki / sonraki alan |
| `Ctrl+1…8` / `Ctrl+9` | Sekme 1…8 / son sekme | | `Ctrl+Shift+N` | Yeni çalışma alanı |
| `Ctrl+Shift+D` | Sekmeyi çoğalt | | `Ctrl+,` | Ayarlar |
| `Ctrl+Shift+M` | Sesi kapat/aç | | `Ctrl+Shift+K` | Kali terminal paneli |
| `Ctrl+R`, `F5` | Yenile | | `Ctrl+D` | Yer imi ekle/kaldır |
| `Ctrl+Shift+R`, `Ctrl+F5` | Önbelleksiz yenile | | `Ctrl+H` | Geçmiş |
| `Alt+←` / `Alt+→` | Geri / ileri | | `Ctrl+Shift+O` | Yer imleri |
| `Ctrl+Shift+E` | Siber araçlar paneli | | `Ctrl+Shift+U` | Tor: yeni kimlik |
| `Ctrl+Shift+Y` | Kodçözücü | | `Ctrl+Alt+S` | Bölünmüş görünüme ekle |
| `F12`, `Ctrl+Shift+I` | Geliştirici araçları | | `Ctrl+Alt+W` | Bölünmüş görünümü kapat |

Hepsi değiştirilebilir: Ayarlar → Kısayollar ya da `[keybindings]` (`"tuş" = "eylem"`; kaldırmak için `""`).
Eylem adlarının tamamı komut paletinde görünür.

## 19. config.toml başvurusu

`%APPDATA%\dev.kuzgun.browser\config.toml`. Yalnızca değiştirmek istediğin anahtarları yazman yeterli; yazmadıkların varsayılanı kullanır.

### `[general]`
| Anahtar | Varsayılan | Açıklama |
|---|---|---|
| `language` | `"tr"` | `tr` ya da `en` |
| `search_engine` | DuckDuckGo | Arama adresi; `{}` aranan metin |
| `homepage` | `"kuzgun:newtab"` | Yeni pencerede açılan sayfa |
| `restore_session` | `true` | Açılışta sekmeleri geri yükle |
| `ask_default_browser` | `true` | Varsayılan değilse açılışta sor |
| `save_passwords` / `autofill` | `true` | WebView2'nin şifre kaydı ve otomatik doldurması |

### `[updates]`
| `auto_check` | `true` | Açılışta yeni sürümü denetle (yalnızca bildirir) |
|---|---|---|
| `endpoint` | GitHub Releases | `latest.json` adresi (https) |

### `[search]`
| `tor_engine` | DuckDuckGo .onion | Tor modunda arama adresi; boşsa normal motor |
|---|---|---|
| `[search.shortcuts]` | g, ddg, b, gh, yt, w, mdn, rs, npm, so, cve, nvd, edb, shodan, crt, vt, gtfo | `kisa = "adres?q={}"` |

### `[appearance]`
| Anahtar | Varsayılan | Açıklama |
|---|---|---|
| `theme` | `"glass"` | `glass`, `terminal`, `minimal` ya da `themes\<ad>.css` |
| `backdrop` | `"mica"` | `mica`, `acrylic`, `tabbed`, `none` |
| `accent` | `"#7c8cff"` | Vurgu rengi |
| `radius` / `content_radius` | `10` / `10` | Arayüz ve sayfa köşe yuvarlaklığı (px) |
| `font_family` / `font_size` | Segoe UI Variable / `13` | Arayüz yazı tipi |
| `density` | `"comfortable"` | `compact` ya da `comfortable` |
| `animations` | `true` | Geçiş animasyonları |
| `custom_css` | `""` | Kabuğa eklenecek serbest CSS |

### `[layout]`
| `tabs` | `"vertical"` | `vertical` ya da `horizontal` |
|---|---|---|
| `sidebar_position` | `"left"` | `left` ya da `right` |
| `sidebar_width` | `260` | 160-600 px |
| `content_margin` | `8` | Sayfa alanının kenar boşluğu (0-40 px) |
| `show_nav_buttons` / `show_address_bar` | `true` | Gezinme düğmeleri ve adres çubuğu |

### `[performance]`
| `suspend_after_secs` | `300` | Arka plan sekmesini uyutma (0 = kapalı) |
|---|---|---|
| `discard_after_secs` | `1800` | Bellekten atma (0 = kapalı) |
| `low_memory_background` | `true` | Arka plan sekmelerine düşük bellek hedefi |
| `keep_audible_awake` | `true` | Ses çalanları uyutma |

### `[network]`
| `default_mode` | `"direct"` | Yeni alanların modu: `direct`, `antidpi`, `tor`, `wireguard`, `proxy` |
|---|---|---|
| `fast_direct` | `true` | Doğrudan modda yerel proxy'yi atla (en hızlı) |
| `doh` | `true` | Proxy'li modlarda DNS-over-HTTPS |
| `doh_servers` | Cloudflare, Quad9 | DoH sunucuları (sırayla denenir) |
| `antidpi_method` | `"tlsrec+split"` | `tlsrec`, `split`, `tlsrec+split` |
| `upstream_proxy` | `"http://127.0.0.1:8080"` | Proxy modu için (http:// ya da socks5://) |
| `wireguard_config` | `""` | WireGuard `.conf` dosyasının tam yolu |

### `[privacy]`
| `adblock` | `true` | Reklam/izleyici engelleme |
|---|---|---|
| `adblock_lists` | EasyList, EasyPrivacy, uBlock ×2 | Filtre listelerinin adresleri |
| `adblock_allowlist` | `[]` | Engellemenin kapalı olduğu siteler |
| `tracking_prevention` | `"strict"` | `none`, `basic`, `balanced`, `strict` |
| `fingerprint_noise` | `true` | Parmak izi gürültüsü |
| `block_webrtc_leak` | `true` | WebRTC IP sızıntısını engelle |
| `encrypt_data` | `true` | Yerel veriyi DPAPI ile şifrele |
| `history_days` | `0` | Bu günden eski geçmişi sil (0 = süresiz) |

### Diğer
| `[extensions] paths` | `[]` | Paketlenmemiş Chrome eklentisi klasörleri |
|---|---|---|
| `[plugins] enabled` | `[]` | Etkin modül adları |
| `[newtab] show_clock` / `shortcuts` | `true` / 4 kutucuk | `{ name = "Ad", url = "https://…" }` |
| `[keybindings]` | bkz. [18](#18-tüm-klavye-kısayolları) | `"ctrl+shift+x" = "eylem"` |

## 20. Sorun giderme

### "Windows bilgisayarınızı korudu" / SmartScreen uyarısı
Bu bir virüs uyarısı değildir: Microsoft Defender kurulum dosyasını taradığında tehdit bulmaz. SmartScreen, **kod imzalama
sertifikası olmayan ve henüz az indirilmiş** her programı "tanınmayan yayımcı" diye işaretler. **Ek bilgi → Yine de çalıştır**.
Kurulum dosyasının gerçekten resmi olduğundan emin olmak için yalnızca GitHub sürüm sayfasından indir. Kalıcı çözüm bir kod imzalama
sertifikasıdır; proje bunun için çalışıyor. Defender kurulum dosyasını gerçekten silerse/karantinaya alırsa lütfen issue aç ve
dosyayı [Microsoft'a yanlış pozitif olarak bildir](https://www.microsoft.com/wdsi/filesubmission).

### Proxy modunda hiçbir site açılmıyor
Burp/ZAP açık değil ya da farklı bir portta. Proxy'yi başlat ya da adresi düzelt (Ayarlar → Ağ → Dış proxy, ya da alana özel:
Araçlar → Kurallar). Kuzgun bu durumda bilerek doğrudan bağlantıya düşmez.

### HTTPS sitelerinde sertifika hatası (Burp)
Araçlar → Kurallar → "sertifikasını kabul et"i işaretle (yalnızca o alan, yalnızca Proxy modunda geçerli).

### Tor bağlanmıyor ya da çok yavaş
İlk bağlantı 30 saniyeyi bulabilir. Ağın Tor'u engelliyorsa bağlanamaz (rozet kırmızı, nedeni bildirimde). Yavaşlık Tor'un
doğasıdır; `Ctrl+Shift+U` yeni devre dener, bazen hızlanır.

### Bir site engelli, Anti-DPI'da da açılmıyor
Ayarlar → Ağ → Anti-DPI yöntemini `tlsrec` ya da `split` yap. IP tabanlı engellerde Anti-DPI işe yaramaz; Tor ya da WireGuard kullan.

### Bir site bozuk görünüyor / giriş yapılamıyor
Adres çubuğundaki kalkandan engelleyiciyi o sitede kapat. Hâlâ bozuksa Ayarlar → Gizlilik → izleyici önlemeyi `balanced` yap.

### Kali kurulumu takıldı / "WSL kurulu değil"
WSL ilk kez etkinleşiyorsa yeniden başlatma gerekir. Sonra paneli açıp tekrar **Kali'yi kur**. BIOS'ta sanallaştırma (VT-x/AMD-V)
kapalıysa WSL2 çalışmaz; PowerShell'de `wsl --status` nedenini söyler.

### Hata bildirirken
Ayarlar → **Hata günlüğü** klasörü açar; `kuzgun.log` dosyasını issue'ya ekle. Günlüğe ziyaret ettiğin adresler yazılmaz.

### Kuzgun açılmıyor / beyaz ekran
WebView2 Runtime bozuk ya da eksik olabilir: [Microsoft'tan yeniden kur](https://developer.microsoft.com/microsoft-edge/webview2/).
Ayar dosyası bozuksa Kuzgun varsayılanlarla açılır; `config.toml`'u düzelt ya da sil.

### Bağlantılar hâlâ eski tarayıcıda açılıyor
Ayarlar → Genel → Varsayılan tarayıcı → **Varsayılan yap**, açılan Windows sayfasında **Varsayılan olarak ayarla**.
Bazı programlar (ör. Teams, Outlook) kendi "bağlantıları Edge'de aç" ayarına sahiptir; onu kapat.

## 21. Sık sorulanlar

**Kuzgun Chrome mu?** Hayır. Sayfaları Windows'taki WebView2 (Chromium tabanlı) motoru çizer; arayüz, ağ katmanı, engelleyici,
araçlar ve her şey Kuzgun'undur. Google hesabıyla senkronizasyon yoktur.

**Chrome Web Mağazası'ndan eklenti kurabilir miyim?** Doğrudan hayır; eklentinin kaynak klasörünü (paketlenmemiş) ekleyebilirsin.

**Ne kadar bellek kullanır?** Arayüz hafiftir; asıl bellek açık sayfalarındır ve her sekme bir Chromium sayfası kadar yer tutar. Sekme uyutma sayesinde arka plan sekmeleri bellekten düşer.

**Verilerim nereye gidiyor?** Hiçbir yere. Telemetri yok; her şey bilgisayarında ve şifreli.

**Linux / macOS?** Şimdilik yalnızca Windows. Linux planlanıyor.

**Açık kaynak mı?** Evet, [MPL-2.0](../LICENSE). Katkı: [CONTRIBUTING.md](../CONTRIBUTING.md).
