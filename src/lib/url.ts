import type { Config } from "./types";
import { t } from "./i18n.svelte";

export const NEWTAB_URL = "kuzgun:newtab";
export const HISTORY_URL = "kuzgun:history";
export const BOOKMARKS_URL = "kuzgun:bookmarks";
export const SETTINGS_URL = "kuzgun:settings";
export const KALI_URL = "kuzgun:kali";

/** "kuzgun:" sayfaları kabukta çizilir, web süreci açmaz. */
export const isInternal = (url: string) => url.startsWith("kuzgun:");

export function internalTitle(url: string): string {
  if (url === HISTORY_URL) return t("history.open");
  if (url === BOOKMARKS_URL) return t("bookmarks.open");
  if (url === SETTINGS_URL) return t("settings.title");
  if (url === KALI_URL) return "Kali";
  return t("tab.newtab_title");
}

export function internalIcon(url: string): string {
  if (url === HISTORY_URL) return "clock";
  if (url === BOOKMARKS_URL) return "star";
  if (url === SETTINGS_URL) return "settings";
  if (url === KALI_URL) return "terminal";
  return "plus";
}

const SCHEMES = /^(https?|file|ftp|about|edge|chrome|view-source|data|blob|kuzgun):/i;
const HOSTLIKE = /^(localhost|\[[0-9a-f:]+\]|(\d{1,3}\.){3}\d{1,3}|([a-z0-9-]+\.)+[a-z]{2,63})(:\d{1,5})?(\/.*)?$/i;
const LOCAL = /^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|\[::1\])/i;

/**
 * Adres çubuğu girdisini URL'ye çevirir.
 *  - Şema varsa aynen kullanılır.
 *  - "example.com", "localhost:3000", "10.0.0.5/admin" → URL.
 *  - "gh tauri" gibi kısayol anahtar kelimeleri → config.search.shortcuts.
 *  - Geri kalan her şey arama motoruna gider.
 */
export function resolveInput(raw: string, cfg: Config | null, mode?: string): string {
  const input = raw.trim();
  if (!input) return NEWTAB_URL;
  if (SCHEMES.test(input)) return input;

  if (!/\s/.test(input) && HOSTLIKE.test(input)) {
    return (LOCAL.test(input) ? "http://" : "https://") + input;
  }

  const shortcuts = cfg?.search.shortcuts ?? {};
  const sp = input.indexOf(" ");
  if (sp > 0) {
    const kw = input.slice(0, sp).toLowerCase();
    const tpl = shortcuts[kw];
    if (tpl) return tpl.replace("{}", encodeURIComponent(input.slice(sp + 1).trim()));
  }

  // Tor modunda .onion arama motoru: istek Tor ağından çıkmaz.
  const torEngine = mode === "tor" ? cfg?.search.tor_engine : "";
  const engine = torEngine || cfg?.general.search_engine || "https://duckduckgo.com/?q={}";
  return engine.replace("{}", encodeURIComponent(input));
}

export function isLikelyUrl(raw: string): boolean {
  const s = raw.trim();
  return SCHEMES.test(s) || (!/\s/.test(s) && HOSTLIKE.test(s));
}

/** Adres çubuğunda gösterilecek kısa biçim. */
export function displayUrl(url: string): string {
  if (!url || url === NEWTAB_URL) return "";
  if (isInternal(url)) return url;
  return url;
}

export function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}
