// Gömülü terminaller. xterm örnekleri panelden bağımsız yaşar: panel kapanıp açılınca geçmiş kaybolmaz.
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import "@xterm/xterm/css/xterm.css";
import { ipc, events } from "./ipc";
import { isLinux } from "./platform";

export type TermKind = "kali" | "kali-root" | "kali-install" | "powershell" | "cmd";

export interface TermInfo {
  id: number;
  kind: TermKind;
  title: string;
  exited: boolean;
  /** Kuzgun ağından geçiyorsa modun adı (tor, antidpi…). */
  net: string | null;
}

interface Live {
  term: Terminal;
  fit: FitAddon;
  el: HTMLDivElement;
}

const TITLES: Record<TermKind, string> = {
  // Linux'ta "kali" terminali sistemin kendi kabuğudur.
  kali: isLinux ? "kabuk" : "kali",
  "kali-root": isLinux ? "root" : "kali (root)",
  "kali-install": "kali kurulum",
  powershell: "PowerShell",
  cmd: "cmd",
};

function themeFromCss(): Record<string, string> {
  const s = getComputedStyle(document.documentElement);
  const v = (n: string, d: string) => s.getPropertyValue(n).trim() || d;
  return {
    background: "#0b0d12",
    foreground: v("--k-text", "#e6e8ef"),
    cursor: v("--k-accent", "#7c8cff"),
    selectionBackground: "#7c8cff55",
  };
}

class Terms {
  list = $state<TermInfo[]>([]);
  active = $state<number | null>(null);
  /** Bir kez kurulunca Kali'nin hazır olup olmadığı (kurulum terminali bitince yeniden denetlenir). */
  onExit: ((info: TermInfo, code: number | null) => void) | null = null;
  private live = new Map<number, Live>();
  private pending = new Map<number, Uint8Array[]>();
  private started = false;

  private start() {
    if (this.started) return;
    this.started = true;
    events.on<{ id: number; data: string }>("term-data", ({ id, data }) => {
      const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      const l = this.live.get(id);
      if (l) l.term.write(bytes);
      else this.pending.set(id, [...(this.pending.get(id) ?? []), bytes]);
    });
    events.on<{ id: number; code: number | null }>("term-exit", ({ id, code }) => {
      const info = this.list.find((x) => x.id === id);
      if (!info) return;
      info.exited = true;
      this.live.get(id)?.term.write(`\r\n\x1b[90m[süreç bitti${code != null ? `: ${code}` : ""}]\x1b[0m\r\n`);
      this.onExit?.(info, code);
    });
  }

  /** workspace verilirse (yalnızca Kali) oturum o alanın ağ modundan geçer. */
  async open(kind: TermKind, workspace: string | null = null): Promise<number> {
    this.start();
    const term = new Terminal({
      fontFamily: '"Cascadia Mono", "Cascadia Code", Consolas, monospace',
      fontSize: 13,
      lineHeight: 1.15,
      cursorBlink: true,
      scrollback: 10000,
      allowProposedApi: false,
      theme: themeFromCss(),
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.loadAddon(new WebLinksAddon((_e, uri) => void ipc.tabCreate(uri, { activate: true })));
    const el = document.createElement("div");
    el.className = "term-host";
    el.style.cssText = "width:100%;height:100%";

    // Ctrl+Shift+C / V: kopyala / yapıştır (Ctrl+C terminalde kesme sinyalidir).
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown" || !e.ctrlKey || !e.shiftKey) return true;
      if (e.code === "KeyC") {
        const sel = term.getSelection();
        if (sel) void navigator.clipboard.writeText(sel);
        return false;
      }
      if (e.code === "KeyV") {
        void navigator.clipboard.readText().then((t) => t && term.paste(t));
        return false;
      }
      return true;
    });

    const { id, net } = await ipc.termOpen(kind, 120, 32, workspace);
    this.live.set(id, { term, fit, el });
    for (const chunk of this.pending.get(id) ?? []) term.write(chunk);
    this.pending.delete(id);
    term.onData((d) => void ipc.termWrite(id, d).catch(() => {}));
    term.onResize(({ cols, rows }) => void ipc.termResize(id, cols, rows).catch(() => {}));
    this.list = [...this.list, { id, kind, title: net ? `${TITLES[kind]} · ${net}` : TITLES[kind], exited: false, net }];
    this.active = id;
    return id;
  }

  /** Terminali verilen kutuya yerleştirir (ilk seferde açar) ve boyutlandırır. */
  attach(id: number, box: HTMLElement) {
    const l = this.live.get(id);
    if (!l) return;
    if (l.el.parentElement !== box) {
      box.replaceChildren(l.el);
      if (!l.term.element) l.term.open(l.el);
    }
    this.fit(id);
    l.term.focus();
  }

  fit(id: number | null) {
    const l = id != null ? this.live.get(id) : undefined;
    if (!l || !l.el.isConnected) return;
    try {
      l.fit.fit();
    } catch {
      /* görünmezken ölçülemez */
    }
  }

  close(id: number) {
    void ipc.termClose(id).catch(() => {});
    this.live.get(id)?.term.dispose();
    this.live.delete(id);
    const i = this.list.findIndex((x) => x.id === id);
    this.list = this.list.filter((x) => x.id !== id);
    if (this.active === id) this.active = this.list[Math.max(0, i - 1)]?.id ?? null;
  }

  /** Komutu terminale yazar; Enter'a kullanıcı basar (çalıştırmadan önce görsün). */
  type(id: number, text: string) {
    void ipc.termWrite(id, text);
    this.live.get(id)?.term.focus();
  }

  focus(id: number | null) {
    if (id != null) this.live.get(id)?.term.focus();
  }
}

export const terms = new Terms();

type Dock = "right" | "bottom";
const saved = (k: string) => localStorage.getItem(`kuzgun.term.${k}`);

/** Terminal panelinin yeri ve boyutu (kabukta saklanır). */
class Panel {
  open = $state(saved("open") === "1");
  dock = $state<Dock>(saved("dock") === "bottom" ? "bottom" : "right");
  width = $state(Number(saved("width")) || 560);
  height = $state(Number(saved("height")) || 300);
  /** Yeni Kali terminalleri Kuzgun ağından geçsin mi? */
  routed = $state(saved("routed") === "1");
  /** Hedef elle girildiyse aktif sekmeyi izlemeyi bırak. */
  target = $state("");
  pinned = $state(false);

  private save() {
    localStorage.setItem("kuzgun.term.open", this.open ? "1" : "0");
    localStorage.setItem("kuzgun.term.dock", this.dock);
    localStorage.setItem("kuzgun.term.width", String(this.width));
    localStorage.setItem("kuzgun.term.height", String(this.height));
    localStorage.setItem("kuzgun.term.routed", this.routed ? "1" : "0");
  }
  toggle(v = !this.open) {
    this.open = v;
    this.save();
  }
  setDock(d: Dock) {
    this.dock = d;
    this.save();
  }
  setRouted(v: boolean) {
    this.routed = v;
    this.save();
  }
  resize(px: number) {
    if (this.dock === "right") this.width = Math.round(Math.min(Math.max(px, 300), window.innerWidth - 420));
    else this.height = Math.round(Math.min(Math.max(px, 150), window.innerHeight - 220));
    this.save();
  }
}

export const termPanel = new Panel();

/** Kabuk için güvenli tek tırnaklı değer: kontrol karakterleri (satır sonu dahil) atılır. */
export function shq(v: string): string {
  const clean = v.replace(/[\x00-\x1f\x7f]/g, "");
  return `'${clean.replace(/'/g, `'\\''`)}'`;
}
