import tr, { type Dict } from "../locales/tr";
import en from "../locales/en";

const dicts: Record<string, Dict> = { tr, en };
export type Key = keyof Dict;

let lang = $state<string>("tr");

export function setLanguage(code: string) {
  lang = dicts[code] ? code : "tr";
  document.documentElement.lang = lang;
}

export function language() {
  return lang;
}

/** Çeviri; {isim} yer tutucularını doldurur. Bilinmeyen anahtar kendisini döndürür. */
export function t(key: Key | string, vars?: Record<string, string | number>): string {
  const dict = dicts[lang] ?? tr;
  let s: string = (dict as Record<string, string>)[key] ?? (tr as Record<string, string>)[key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}
