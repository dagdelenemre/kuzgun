# Katkı rehberi

Kuzgun'a katkı vermek istediğin için teşekkürler! Hata bildirimi, öneri, çeviri, tema, modül ya da kod: hepsi değerli.
*English speakers: issues and pull requests in English are welcome too.*

## Başlamadan önce
- Büyük bir değişiklik düşünüyorsan önce bir **issue** aç; yön üzerinde anlaşalım, emeğin boşa gitmesin.
- Güvenlik açıklarını issue olarak **açma**: [SECURITY.md](SECURITY.md)'deki yolu izle.
- Tasarım kararları ve gerekçeleri: [docs/KARARLAR.md](docs/KARARLAR.md).

## Geliştirme ortamı
Gereksinimler: Windows 10/11, Rust 1.92+ (`rustup update`), Node 22+, pnpm, WebView2 Runtime.

```powershell
pnpm install
pnpm tauri dev                      # geliştirme (sıcak yeniden yükleme)
cd src-tauri; cargo test --lib      # Rust testleri
pnpm check                          # Svelte/TypeScript tip denetimi
```

Kendi profilini kirletmeden denemek için yalıtılmış profil kullan:

```powershell
$env:KUZGUN_PROFILE_DIR = "$env:TEMP\kuzgun-dev"; pnpm tauri dev
```

## Proje yapısı
| Klasör | İçerik |
|---|---|
| `src-tauri/src/` | Rust çekirdek: sekmeler (WebView2), ağ katmanı (`net/`), engelleme, şifreleme, terminal, komutlar |
| `src/` | Svelte 5 arayüz (kabuk): bileşenler, durum (`lib/store.svelte.ts`), çeviriler (`locales/`) |
| `src/themes/` | Hazır CSS temaları — rehber: [docs/TEMALAR.md](docs/TEMALAR.md) |
| `docs/` | Kararlar, tema ve modül belgeleri, marka dosyaları |

## Kurallar
- **Biçim:** Rust için `cargo fmt`, kalanlar için mevcut stil (2 boşluk, çift tırnak).
- **Testler:** davranış değiştiren her Rust değişikliğine test ekle; `cargo test --lib` ve `pnpm check` temiz geçmeli.
- **Çeviri:** arayüzde görünen her metin `src/locales/tr.ts` **ve** `src/locales/en.ts` içinde olmalı.
- **Gizlilik ilkeleri:** varsayılan olarak hiçbir veri dışarı gitmez; telemetri eklenmez; seçilen ağ yolu çalışmazsa asla
  sessizce doğrudan bağlantıya düşülmez. Bu ilkeleri gevşeten değişiklikler kabul edilmez.
- **Commit mesajları:** kısa bir başlık satırı + gerekirse neden yapıldığını anlatan gövde. Türkçe ya da İngilizce olabilir.

## Pull request süreci
1. Depoyu fork'la, `main`'den bir dal aç (`ozellik/kisa-ad`, `duzeltme/kisa-ad`).
2. Değişikliği yap, testleri çalıştır.
3. PR açarken şablonu doldur; arayüz değiştiyse ekran görüntüsü ekle.
4. CI yeşil olmalı. İnceleme sonrası birleştirilir.

Gönderdiğin katkılar, projenin lisansı olan [MPL-2.0](LICENSE) ile lisanslanmış kabul edilir.

## Davranış kuralları
Bu projede herkesin [Davranış Kuralları](CODE_OF_CONDUCT.md)'na uyması beklenir.
