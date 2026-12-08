# Temalar ve özelleştirme

## Hızlı başlangıç
1. `Ctrl+,` ile `config.toml` dosyasını aç. Kaydettiğin an uygulanır.
2. Kendi temanı `%APPDATA%\dev.kuzgun.browser\themes\<ad>.css` olarak kaydet, ardından `config.toml`'da `theme = "<ad>"` yaz.
   İlk açılışta örnek olarak `ornek.css` oluşturulur.
3. Ufak değişiklikler için `[appearance] custom_css = "..."` yeterli.
4. Komut paleti (`Ctrl+K`) → "Tema: …" ile temalar arasında geçebilirsin.

## CSS değişkenleri
| Değişken | Açıklama |
|---|---|
| `--k-accent` | Vurgu rengi (config: `accent`) |
| `--k-radius`, `--k-content-radius` | Arayüz / sayfa alanı köşe yuvarlaklığı |
| `--k-font`, `--k-font-size` | Yazı tipi |
| `--k-sidebar-width`, `--k-content-margin` | Yerleşim ölçüleri |
| `--k-bg` | Arka plan efekti kapalıyken pencere arka planı |
| `--k-bg-translucent` | Mica/Acrylic açıkken pencerenin üstüne binen yarı saydam renk |
| `--k-sidebar` | Kenar çubuğu arka planı |
| `--k-text`, `--k-text-dim` | Metin renkleri |
| `--k-border`, `--k-hover` | Kenarlık, üzerine gelme |
| `--k-tab-active`, `--k-tab-active-shadow`, `--k-pinned` | Sekmeler |
| `--k-input`, `--k-input-hover`, `--k-input-focus` | Adres çubuğu ve arama kutuları |
| `--k-content-bg`, `--k-content-shadow` | Sayfa alanı (yeni sekme sayfası) |
| `--k-popup`, `--k-popup-shadow`, `--k-overlay-dim` | Komut paleti ve katman |
| `--k-tab-height`, `--k-control-height`, `--k-anim` | Yoğunluk ve animasyon |

`config.toml`'daki değerler (`accent`, `radius`…) satır içi stil olarak verildiği için temada ezmek istersen `!important` kullan (bkz. `terminal` teması).

Değişkenlerin dışında herhangi bir seçiciyi de hedefleyebilirsin: `.sidebar`, `.tab`, `.tab.active`, `.address`, `.palette`, `.newtab .clock`…

## Kısayollar
`[keybindings]` tablosunda `"tuş" = "eylem"` biçiminde. Kaldırmak için değeri `""` yap.
Eylem adlarını komut paletinde görebilirsin. Kısayollar sayfa odaktayken de çalışır.
