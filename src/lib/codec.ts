// Kodçözücü işlemleri. Her işlem metin alır, metin döndürür; zincir halinde uygulanır (CyberChef "tarif" mantığı).

export interface Op {
  id: string;
  label: string;
  group: "encode" | "decode" | "hash" | "format" | "text";
  run: (s: string) => string | Promise<string>;
}

const enc = new TextEncoder();
const dec = new TextDecoder("utf-8", { fatal: false });

function bytesToB64(b: Uint8Array): string {
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
}

function b64ToBytes(s: string): Uint8Array {
  const clean = s.replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/");
  const padded = clean + "===".slice((clean.length + 3) % 4);
  const bin = atob(padded);
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

export const b64encode = (s: string) => bytesToB64(enc.encode(s));
export const b64decode = (s: string) => dec.decode(b64ToBytes(s));
const b64urlEncode = (s: string) => b64encode(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

const hexEncode = (s: string) => Array.from(enc.encode(s), (b) => b.toString(16).padStart(2, "0")).join("");
function hexDecode(s: string): string {
  const clean = s.replace(/^0x/i, "").replace(/[\s:,-]|\\x|0x/gi, "");
  if (clean.length % 2 || /[^0-9a-f]/i.test(clean)) throw new Error("geçersiz hex");
  return dec.decode(Uint8Array.from(clean.match(/../g) ?? [], (h) => parseInt(h, 16)));
}

const HTML: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const htmlEncode = (s: string) => s.replace(/[&<>"']/g, (c) => HTML[c]);
function htmlDecode(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (m, e: string) => {
    if (e[0] === "#") {
      const n = e[1] === "x" || e[1] === "X" ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      return Number.isFinite(n) ? String.fromCodePoint(n) : m;
    }
    const named: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };
    return named[e.toLowerCase()] ?? m;
  });
}

const unicodeEscape = (s: string) =>
  Array.from(s, (c) => {
    const cp = c.codePointAt(0)!;
    return cp < 128 ? c : cp > 0xffff ? `\\u{${cp.toString(16)}}` : `\\u${cp.toString(16).padStart(4, "0")}`;
  }).join("");
const unicodeUnescape = (s: string) =>
  s
    .replace(/\\u\{([0-9a-f]+)\}/gi, (_, h) => String.fromCodePoint(parseInt(h, 16)))
    .replace(/\\u([0-9a-f]{4})/gi, (_, h) => String.fromCharCode(parseInt(h, 16)))
    .replace(/\\x([0-9a-f]{2})/gi, (_, h) => String.fromCharCode(parseInt(h, 16)));

const rot13 = (s: string) =>
  s.replace(/[a-z]/gi, (c) => {
    const b = c <= "Z" ? 65 : 97;
    return String.fromCharCode(((c.charCodeAt(0) - b + 13) % 26) + b);
  });

export function jwtDecode(token: string): string {
  const parts = token.trim().split(".");
  if (parts.length < 2) throw new Error("JWT değil (en az iki parça olmalı)");
  const header = JSON.parse(b64decode(parts[0]));
  const payload = JSON.parse(b64decode(parts[1]));
  const notes: string[] = [];
  for (const k of ["iat", "nbf", "exp"] as const) {
    if (typeof payload[k] === "number") notes.push(`${k}: ${new Date(payload[k] * 1000).toISOString()}`);
  }
  if (typeof payload.exp === "number") {
    notes.push(payload.exp * 1000 < Date.now() ? "⚠ süresi dolmuş" : "✓ süresi dolmamış");
  }
  if (String(header.alg).toLowerCase() === "none") notes.push("⚠ alg=none: imza yok");
  return [
    "// başlık",
    JSON.stringify(header, null, 2),
    "// yük",
    JSON.stringify(payload, null, 2),
    "// imza (base64url)",
    parts[2] || "(yok)",
    ...(notes.length ? ["// notlar", ...notes] : []),
  ].join("\n");
}

// ── MD5 (RFC 1321) — WebCrypto'da yok ──
export function md5(input: string): string {
  const msg = enc.encode(input);
  const K = Array.from({ length: 64 }, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 2 ** 32) >>> 0);
  const S = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
  const len = msg.length;
  const words = new Uint32Array((((len + 8) >> 6) + 1) * 16);
  for (let i = 0; i < len; i++) words[i >> 2] |= msg[i] << ((i % 4) * 8);
  words[len >> 2] |= 0x80 << ((len % 4) * 8);
  words[words.length - 2] = (len * 8) >>> 0;
  words[words.length - 1] = Math.floor((len * 8) / 2 ** 32);
  let [a0, b0, c0, d0] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
  for (let off = 0; off < words.length; off += 16) {
    let [a, b, c, d] = [a0, b0, c0, d0];
    for (let i = 0; i < 64; i++) {
      let f: number, g: number;
      if (i < 16) [f, g] = [(b & c) | (~b & d), i];
      else if (i < 32) [f, g] = [(d & b) | (~d & c), (5 * i + 1) % 16];
      else if (i < 48) [f, g] = [b ^ c ^ d, (3 * i + 5) % 16];
      else [f, g] = [c ^ (b | ~d), (7 * i) % 16];
      const tmp = d;
      d = c;
      c = b;
      const x = (a + f + K[i] + words[off + g]) >>> 0;
      const sh = S[(i >> 4) * 4 + (i % 4)];
      b = (b + ((x << sh) | (x >>> (32 - sh)))) >>> 0;
      a = tmp;
    }
    a0 = (a0 + a) >>> 0;
    b0 = (b0 + b) >>> 0;
    c0 = (c0 + c) >>> 0;
    d0 = (d0 + d) >>> 0;
  }
  return [a0, b0, c0, d0]
    .map((w) => Array.from({ length: 4 }, (_, i) => ((w >>> (i * 8)) & 0xff).toString(16).padStart(2, "0")).join(""))
    .join("");
}

async function sha(alg: string, s: string): Promise<string> {
  const h = await crypto.subtle.digest(alg, enc.encode(s));
  return Array.from(new Uint8Array(h), (b) => b.toString(16).padStart(2, "0")).join("");
}

function tsToDate(s: string): string {
  return s
    .split(/\s+/)
    .filter(Boolean)
    .map((t) => {
      const n = Number(t);
      if (!Number.isFinite(n)) return `${t} → ?`;
      const ms = n > 1e12 ? n : n * 1000;
      return `${t} → ${new Date(ms).toISOString()}`;
    })
    .join("\n");
}

export const OPS: Op[] = [
  { id: "b64enc", label: "Base64 kodla", group: "encode", run: b64encode },
  { id: "b64dec", label: "Base64 çöz", group: "decode", run: b64decode },
  { id: "b64urlenc", label: "Base64URL kodla", group: "encode", run: b64urlEncode },
  { id: "urlenc", label: "URL kodla", group: "encode", run: encodeURIComponent },
  { id: "urlencall", label: "URL kodla (tüm karakterler)", group: "encode", run: (s) => Array.from(enc.encode(s), (b) => "%" + b.toString(16).toUpperCase().padStart(2, "0")).join("") },
  { id: "urldec", label: "URL çöz", group: "decode", run: (s) => decodeURIComponent(s.replace(/\+/g, " ")) },
  { id: "htmlenc", label: "HTML varlık kodla", group: "encode", run: htmlEncode },
  { id: "htmldec", label: "HTML varlık çöz", group: "decode", run: htmlDecode },
  { id: "hexenc", label: "Hex kodla", group: "encode", run: hexEncode },
  { id: "hexdec", label: "Hex çöz", group: "decode", run: hexDecode },
  { id: "uniesc", label: "Unicode kaçış (\\uXXXX)", group: "encode", run: unicodeEscape },
  { id: "uniunesc", label: "Unicode kaçışı çöz", group: "decode", run: unicodeUnescape },
  { id: "jwt", label: "JWT çöz", group: "decode", run: jwtDecode },
  { id: "md5", label: "MD5", group: "hash", run: md5 },
  { id: "sha1", label: "SHA-1", group: "hash", run: (s) => sha("SHA-1", s) },
  { id: "sha256", label: "SHA-256", group: "hash", run: (s) => sha("SHA-256", s) },
  { id: "sha512", label: "SHA-512", group: "hash", run: (s) => sha("SHA-512", s) },
  { id: "jsonpretty", label: "JSON güzelleştir", group: "format", run: (s) => JSON.stringify(JSON.parse(s), null, 2) },
  { id: "jsonmin", label: "JSON küçült", group: "format", run: (s) => JSON.stringify(JSON.parse(s)) },
  { id: "ts", label: "Unix zamanı → tarih", group: "format", run: tsToDate },
  { id: "rot13", label: "ROT13", group: "text", run: rot13 },
  { id: "reverse", label: "Ters çevir", group: "text", run: (s) => Array.from(s).reverse().join("") },
  { id: "upper", label: "BÜYÜK HARF", group: "text", run: (s) => s.toLocaleUpperCase("tr") },
  { id: "lower", label: "küçük harf", group: "text", run: (s) => s.toLocaleLowerCase("tr") },
];

export const opById = (id: string) => OPS.find((o) => o.id === id);

/** Zinciri uygular; hata olursa hangi adımda olduğunu söyler. */
export async function runRecipe(input: string, ids: string[]): Promise<{ output: string; error?: string }> {
  let cur = input;
  for (const [i, id] of ids.entries()) {
    const op = opById(id);
    if (!op) continue;
    try {
      cur = await op.run(cur);
    } catch (e) {
      return { output: cur, error: `${i + 1}. adım (${op.label}): ${(e as Error).message}` };
    }
  }
  return { output: cur };
}

/** Girdinin neye benzediğine göre önerilen ilk işlem. */
export function suggest(input: string): string | null {
  const s = input.trim();
  if (!s) return null;
  if (/^eyJ[\w-]+\.[\w-]+\.?[\w-]*$/.test(s)) return "jwt";
  if (/%[0-9a-f]{2}/i.test(s)) return "urldec";
  if (/&(#\d+|#x[0-9a-f]+|[a-z]+);/i.test(s)) return "htmldec";
  if (/\\u[0-9a-f]{4}|\\x[0-9a-f]{2}/i.test(s)) return "uniunesc";
  if (/^(0x)?([0-9a-f]{2})+$/i.test(s.replace(/\s/g, "")) && s.length >= 8) return "hexdec";
  if (/^[A-Za-z0-9+/_-]+={0,2}$/.test(s) && s.length >= 8 && s.length % 4 !== 1) return "b64dec";
  if (/^\d{10}(\d{3})?$/.test(s)) return "ts";
  return null;
}
