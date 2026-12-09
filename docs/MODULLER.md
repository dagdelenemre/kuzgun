# Kuzgun modülleri (JS eklenti API'si)

Modül, tarayıcının kabuğuna (sekme çubuğu, palet, araç paneli) özellik ekleyen bir ES modülüdür.

> ⚠ **Güvenlik:** Modüller kabuğun içinde **tüm yetkilerle** çalışır: sekmeleri okuyabilir, her sayfada
> CDP ile kod çalıştırabilir, ayarları değiştirebilir. Bu yüzden yalnızca `config.toml`'daki
> `[plugins] enabled` listesine adı yazılmış modüller yüklenir. Kaynağını okumadığın modülü etkinleştirme.

## Kurulum
1. `%APPDATA%\dev.kuzgun.browser\plugins\<ad>\plugin.js` dosyasını oluştur
   (Ayarlar → Modüller → "Modül klasörünü aç" örnek bir modül de oluşturur).
2. Ayarlar → Modüller'den etkinleştir (ya da `config.toml`: `[plugins] enabled = ["<ad>"]`).
3. Etkinleştirme anında yüklenir; kapatmak için tarayıcıyı yeniden başlat.

Modül adı yalnızca harf, rakam, `-` ve `_` içerebilir.

## İskelet
```js
// @description Modülün tek satırlık açıklaması (ayarlarda görünür)
export function activate(kuzgun) {
  kuzgun.commands.register({ id: "selam", label: "Selam ver", run: () => kuzgun.notify("Selam!") });
}
```

## API (`kuzgun`)
| Üye | Açıklama |
|---|---|
| `version` | API sürümü (şu an `1`) |
| `name` | Modülün adı |
| `language()` | Arayüz dili: `"tr"` / `"en"` |
| `commands.register({ id, label, icon?, run })` | Komut paletine komut ekler. Eylem kimliği `plugin.<ad>.<id>` olur; `config.toml`'da kısayol atanabilir |
| `commands.run(id, arg?)` | Herhangi bir eylemi çalıştırır (ör. `"tab.new"`, `"split.add_next"`) |
| `panels.register({ id, title, icon?, render(el) })` | Araç paneline (Ctrl+Shift+E) sekme ekler. `render` kutuya çizer; döndürdüğü fonksiyon panel kapanınca çağrılır |
| `tabs.list()` | Aktif alanın sekmeleri (`{ id, url, title, favicon, state, pinned, … }`) |
| `tabs.active()` | Aktif sekme ya da `null` |
| `tabs.open(url, { background? })` | Yeni sekme |
| `tabs.navigate(id, url)` / `tabs.activate(id)` / `tabs.close(id)` | Sekme işlemleri |
| `tabs.onUpdated(cb)` / `tabs.onActiveChanged(cb)` | Olaylara abone olur; aboneliği bitiren fonksiyon döndürür |
| `cdp(tabId, method, params)` | Chrome DevTools Protocol çağrısı, ör. `kuzgun.cdp(id, "Runtime.evaluate", { expression: "document.title" })` |
| `storage.get(k)` / `set(k, v)` / `remove(k)` | Modüle özel kalıcı depo (metin) |
| `notify(text)` | Sağ altta kısa bildirim |

İkonlar: `plus`, `x`, `search`, `star`, `clock`, `copy`, `code`, `pin`, `shield`, `globe`, `lock`, `sliders`,
`activity`, `database`, `repeat`, `folder`, `settings`, `columns`, `palette`… (tam liste: `src/components/Icon.svelte`).

Panel içeriğinde kabuğun CSS değişkenlerini kullanabilirsin: `var(--k-text)`, `var(--k-input)`, `var(--k-border)`…
(bkz. [TEMALAR.md](TEMALAR.md)).
