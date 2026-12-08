// Kısayol eşleştirme. Biçim: "ctrl+shift+t". Aynı ad kuralları Rust tarafında (keys.rs) da uygulanır,
// böylece içerik sayfası odaktayken de kısayollar çalışır.

const MOD_ORDER = ["ctrl", "alt", "shift", "meta"] as const;

/** Klavye düzeninden bağımsız tuş adı (Türkçe Q'da da "ctrl+t" çalışsın diye e.code kullanılır). */
export function keyName(e: KeyboardEvent): string | null {
  const c = e.code;
  if (c.startsWith("Key")) return c.slice(3).toLowerCase();
  if (c.startsWith("Digit")) return c.slice(5);
  if (c.startsWith("Numpad") && /\d$/.test(c)) return c.slice(6);
  if (/^F\d{1,2}$/.test(c)) return c.toLowerCase();
  const map: Record<string, string> = {
    ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down",
    Tab: "tab", Enter: "enter", Escape: "esc", Space: "space", Backspace: "backspace",
    Delete: "delete", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown",
    Comma: ",", Period: ".", Slash: "/", Minus: "-", Equal: "=", Semicolon: ";",
    BracketLeft: "[", BracketRight: "]", Backslash: "\\", Quote: "'", Backquote: "`",
    NumpadAdd: "=", NumpadSubtract: "-",
  };
  if (map[c]) return map[c];
  // Tarama kodu olmayan sentetik tuşlarda (AutoHotkey, SendKeys) e.code boş gelir: e.key'e düş.
  const k = e.key;
  if (k.length === 1) return k.toLowerCase() === "+" ? "=" : k.toLowerCase();
  const named: Record<string, string> = {
    ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down",
    Tab: "tab", Enter: "enter", Escape: "esc", Backspace: "backspace", Delete: "delete",
    Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown",
  };
  if (/^F\d{1,2}$/.test(k)) return k.toLowerCase();
  return named[k] ?? null;
}

export function comboFromEvent(e: KeyboardEvent): string | null {
  const k = keyName(e);
  if (!k) return null;
  const mods = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "meta"].filter(Boolean);
  return [...mods, k].join("+");
}

/** Kullanıcının yazdığı kısayolu kanonik biçime getirir ("Shift+Ctrl+T" → "ctrl+shift+t"). */
export function normalizeCombo(s: string): string {
  const parts = s.toLowerCase().replace(/\s+/g, "").split("+").filter(Boolean);
  const alias: Record<string, string> = { control: "ctrl", cmd: "meta", win: "meta", super: "meta", option: "alt", escape: "esc", plus: "=" };
  const norm = parts.map((p) => alias[p] ?? p);
  const mods = MOD_ORDER.filter((m) => norm.includes(m));
  const key = norm.filter((p) => !(MOD_ORDER as readonly string[]).includes(p));
  return [...mods, ...key].join("+");
}

/** config.keybindings (kısayol → eylem) tablosunu kanonik hale getirir. */
export function buildKeymap(bindings: Record<string, string>): Map<string, string> {
  const m = new Map<string, string>();
  for (const [combo, action] of Object.entries(bindings)) {
    if (action) m.set(normalizeCombo(combo), action);
  }
  return m;
}

/** Bir eylemin ilk kısayolunu okunur biçimde verir (palette göstermek için). */
export function prettyKeysFor(action: string, bindings: Record<string, string>): string | undefined {
  const combo = Object.entries(bindings).find(([, a]) => a === action)?.[0];
  if (!combo) return undefined;
  return normalizeCombo(combo)
    .split("+")
    .map((p) => (p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1)))
    .join(" + ");
}
