// @description Örnek modül: sekme adreslerini kopyalama komutu ve site notları paneli.
//
// Kuzgun modülü bir ES modülüdür ve `activate(kuzgun)` fonksiyonunu dışa aktarır.
// API'nin tamamı: docs/MODULLER.md
// Bu modül tarayıcının tüm yetkileriyle çalışır; yalnızca güvendiğin kodu etkinleştir.

export function activate(kuzgun) {
  // 1) Komut: palette (Ctrl+K) görünür.
  kuzgun.commands.register({
    id: "copy-urls",
    label: "Açık sekmelerin adreslerini kopyala",
    icon: "copy",
    run: async () => {
      const urls = kuzgun.tabs.list().filter((t) => !t.url.startsWith("kuzgun:")).map((t) => t.url);
      await navigator.clipboard.writeText(urls.join("\n"));
      kuzgun.notify(`${urls.length} adres panoya kopyalandı`);
    },
  });

  // 2) Panel: araç paneline (Ctrl+Shift+E) yeni bir sekme ekler.
  kuzgun.panels.register({
    id: "notes",
    title: "Notlar",
    icon: "pin",
    render(el) {
      const host = () => {
        try {
          return new URL(kuzgun.tabs.active()?.url ?? "").hostname;
        } catch {
          return "";
        }
      };
      el.innerHTML = `
        <div style="padding:12px;display:flex;flex-direction:column;gap:8px;height:100%">
          <b data-h></b>
          <textarea data-t style="flex:1;min-height:200px;resize:none;padding:8px;border-radius:8px;
            border:1px solid var(--k-border);background:var(--k-input);color:var(--k-text);font:inherit"></textarea>
          <small style="color:var(--k-text-dim)">Notlar site başına bu modülün deposunda saklanır.</small>
        </div>`;
      const h = el.querySelector("[data-h]");
      const ta = el.querySelector("[data-t]");
      const load = () => {
        h.textContent = host() || "(site yok)";
        ta.value = kuzgun.storage.get(`note:${host()}`) ?? "";
      };
      ta.addEventListener("input", () => kuzgun.storage.set(`note:${host()}`, ta.value));
      load();
      // Sekme değişince notu yenile; dönen fonksiyon panel kapanınca çağrılır.
      return kuzgun.tabs.onActiveChanged(load);
    },
  });
}
