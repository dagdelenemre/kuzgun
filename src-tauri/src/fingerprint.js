// Kuzgun parmak izi koruması. Her belgeden önce çalışır (tüm çerçevelerde).
// Canvas / WebGL / Ses okumalarına site + oturum başına SABİT küçük gürültü ekler:
// aynı oturumda aynı site her seferinde aynı değeri görür (tutarlı), farklı site/oturumda değer değişir.
(() => {
  "use strict";
  const SEED = __KUZGUN_SEED__ >>> 0;
  let base = SEED;
  for (const ch of String(location.hostname)) base = Math.imul(base ^ ch.charCodeAt(0), 16777619) >>> 0;
  const noiseAt = (i) => {
    let x = (base ^ Math.imul(i + 1, 2654435761)) >>> 0;
    x ^= x >>> 15; x = Math.imul(x, 2246822519) >>> 0; x ^= x >>> 13;
    return x >>> 0;
  };

  // Değiştirilen fonksiyonlar toString() ile "native code" görünür.
  const natives = new WeakSet();
  const fnToString = Function.prototype.toString;
  const toStringProxy = function toString() {
    return natives.has(this) ? `function ${this.name}() { [native code] }` : fnToString.call(this);
  };
  natives.add(toStringProxy);
  Object.defineProperty(Function.prototype, "toString", { value: toStringProxy, writable: true, configurable: true });

  const patch = (proto, name, make) => {
    if (!proto || typeof proto[name] !== "function") return;
    const orig = proto[name];
    const fn = make(orig);
    // Ad ve parametre sayısı özgünüyle aynı olsun: boş ad ("") değiştirildiğini ele verirdi.
    Object.defineProperty(fn, "name", { value: orig.name, configurable: true });
    Object.defineProperty(fn, "length", { value: orig.length, configurable: true });
    natives.add(fn);
    Object.defineProperty(proto, name, { value: fn, writable: true, configurable: true });
  };

  // ── Canvas ──
  const noisePixels = (data, offset) => {
    // Her 37 pikselden birinin en düşük bitini değiştir (gözle görülmez).
    for (let p = 0; p < data.length; p += 4) {
      const n = noiseAt((p >> 2) + offset);
      if (n % 37 === 0) data[p + (n % 3)] ^= 1;
    }
  };
  const ctxProto = window.CanvasRenderingContext2D && CanvasRenderingContext2D.prototype;
  const origGetImageData = ctxProto && ctxProto.getImageData;
  patch(ctxProto, "getImageData", (orig) => function (...args) {
    const img = orig.apply(this, args);
    try { noisePixels(img.data, (args[0] | 0) + (args[1] | 0) * 4099); } catch (_) {}
    return img;
  });
  const noisyCopy = (canvas) => {
    if (!origGetImageData || !canvas.width || !canvas.height || canvas.width * canvas.height > 4e6) return null;
    try {
      const copy = document.createElement("canvas");
      copy.width = canvas.width; copy.height = canvas.height;
      const c = copy.getContext("2d");
      c.drawImage(canvas, 0, 0);
      const img = origGetImageData.call(c, 0, 0, copy.width, copy.height);
      noisePixels(img.data, 0);
      c.putImageData(img, 0, 0);
      return copy;
    } catch (_) { return null; }
  };
  const canvasProto = window.HTMLCanvasElement && HTMLCanvasElement.prototype;
  patch(canvasProto, "toDataURL", (orig) => function (...args) {
    const copy = noisyCopy(this);
    return orig.apply(copy || this, args);
  });
  patch(canvasProto, "toBlob", (orig) => function (...args) {
    const copy = noisyCopy(this);
    return orig.apply(copy || this, args);
  });

  // ── WebGL: ekran kartı modeli yerine genel bir ad (motora ve moda göre Kuzgun doldurur) ──
  const GENERIC = __KUZGUN_GL__;
  for (const P of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    if (!P) continue;
    patch(P.prototype, "getParameter", (orig) => function (pname) {
      return pname in GENERIC ? GENERIC[pname] : orig.call(this, pname);
    });
  }

  // ── Ses ──
  const touched = new WeakSet();
  patch(window.AudioBuffer && AudioBuffer.prototype, "getChannelData", (orig) => function (...args) {
    const data = orig.apply(this, args);
    if (!touched.has(data)) {
      touched.add(data);
      for (let i = 0; i < data.length; i += 97) data[i] += ((noiseAt(i) % 1000) - 500) * 1e-9;
    }
    return data;
  });
  patch(window.AnalyserNode && AnalyserNode.prototype, "getFloatFrequencyData", (orig) => function (arr) {
    orig.call(this, arr);
    for (let i = 0; i < arr.length; i += 7) arr[i] += ((noiseAt(i) % 100) - 50) * 1e-6;
  });
})();
