// Kuzgun — Linux Tor kimliği. Tor alanlarında her çerçevede, sayfa betiklerinden önce çalışır.
// Motor WebKit olduğu için kimlik Mac'teki Safari'dir (tarayıcı kimliği WebKit ayarından gelir); burada JavaScript'in
// gördüğü ve kimlikle çelişen değerler düzeltilir:
//  * navigator.platform           Linux x86_64 → MacIntel
//  * WebGL üretici / çizici       Mesa / sürücü adı → Safari'nin gösterdiği değerler
//  * blob: / data: adresli Worker'lar: aynı düzeltmeler worker'ın içinde de yapılır.
// Getter ve yöntemlerin adı ile uzunluğu özgünleriyle aynı tutulur. Bir şey ters giderse özgün davranış kalır.
(() => {
  "use strict";
  const PLATFORM = "MacIntel";
  const GL = { 0x1f00: "WebKit", 0x1f01: "WebKit WebGL", 0x9245: "Apple Inc.", 0x9246: "Apple GPU" };

  // Worker'ın içinde de çalışan kısım: kendi kendine yeterli olmalı (worker'a metin olarak eklenir).
  const patchScope = (scope, platform, gl) => {
    const getter = (proto, prop, value) => {
      try {
        const d = Object.getOwnPropertyDescriptor(proto, prop);
        if (!d || !d.get) return;
        const name = d.get.name;
        Object.defineProperty(proto, prop, { ...d, get: { [name]() { return value; } }[name] });
      } catch (_) {}
    };
    const nav = scope.Navigator || scope.WorkerNavigator;
    if (nav) getter(nav.prototype, "platform", platform);
    for (const ctx of ["WebGLRenderingContext", "WebGL2RenderingContext"]) {
      const C = scope[ctx];
      if (!C) continue;
      const orig = C.prototype.getParameter;
      const wrapped = {
        getParameter(p) {
          const r = orig.apply(this, arguments);
          return typeof r === "string" && Object.prototype.hasOwnProperty.call(gl, p) ? gl[p] : r;
        },
      }.getParameter;
      try {
        Object.defineProperty(C.prototype, "getParameter", { value: wrapped, writable: true, configurable: true, enumerable: true });
      } catch (_) {}
    }
  };
  patchScope(self, PLATFORM, GL);

  // ── Worker'lar ──
  // Kullanıcı betikleri worker'lara giremez. Parmak izi betikleri worker'ı çoğunlukla blob: ya da data: adresiyle
  // başlatır; bunların başına aynı düzeltme eklenir. Adres zaten blob olduğu için worker'ın göreli adresleri değişmez.
  // http(s) adresli worker'lara dokunulmaz: blob'a çevirmek içlerindeki göreli importScripts/fetch'i bozardı.
  if (typeof window === "undefined") return;
  const prefix = `(${patchScope.toString()})(self, ${JSON.stringify(PLATFORM)}, ${JSON.stringify(GL)});\n`;
  const rewrite = (url) => {
    try {
      const s = String(url);
      if (!/^(blob|data):/i.test(s)) return url;
      const x = new XMLHttpRequest();
      x.open("GET", s, false); // eşzamanlı: Worker kurucusu adresi hemen ister
      x.send();
      if (x.status !== 200 && x.status !== 0) return url;
      return URL.createObjectURL(new Blob([prefix, x.responseText], { type: "text/javascript" }));
    } catch (_) {
      return url;
    }
  };
  for (const name of ["Worker", "SharedWorker"]) {
    const Orig = window[name];
    if (typeof Orig !== "function") continue;
    const P = new Proxy(Orig, {
      construct(target, args, newTarget) {
        if (args.length > 0) args = [rewrite(args[0]), ...args.slice(1)];
        return Reflect.construct(target, args, newTarget === P ? target : newTarget);
      },
    });
    try {
      Object.defineProperty(window, name, { value: P, writable: true, configurable: true, enumerable: false });
    } catch (_) {}
  }
})();
