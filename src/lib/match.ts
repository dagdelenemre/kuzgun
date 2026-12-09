// Betik eşleşme desenleri (Chrome "match pattern" + basit glob). Aynı kurallar
// src-tauri/src/userscripts.rs içindeki GLOB_JS'te de var: ikisini birlikte değiştir.

const esc = (x: string) => x.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*");

export function patternToRegExp(p: string): RegExp {
  if (p === "<all_urls>") return /^(https?|wss?|file):/;
  const m = /^(\*|[a-z-]+):\/\/([^/]*)(\/.*)?$/i.exec(p);
  if (!m) return new RegExp("^" + esc(p) + "$"); // @include tarzı glob
  const scheme = m[1] === "*" ? "(?:https?|wss?)" : esc(m[1]);
  const host = m[2] === "*" ? "[^/]*" : m[2].startsWith("*.") ? "(?:[^/]*\\.)?" + esc(m[2].slice(2)) : esc(m[2]);
  const path = m[3] ? esc(m[3]) : "/.*";
  return new RegExp("^" + scheme + "://" + host + "(?::\\d+)?" + path + "$");
}

export function matchesAny(url: string, patterns: string[]): boolean {
  return patterns.some((p) => {
    try {
      return patternToRegExp(p).test(url);
    } catch {
      return false;
    }
  });
}
