// Kuzgun modülleri: kabuğun içinde çalışan ES modülleri. API belgesi: docs/MODULLER.md
import { ipc, events } from "./ipc";
import { app } from "./store.svelte";
import { register, runAction } from "./actions";
import { language } from "./i18n.svelte";
import type { Tab } from "./types";

export interface PluginPanel {
  key: string;
  plugin: string;
  title: string;
  icon: string;
  render: (el: HTMLElement) => void | (() => void);
}

class Plugins {
  panels = $state<PluginPanel[]>([]);
  errors = $state<Record<string, string>>({});
  loaded = $state<string[]>([]);
  toasts = $state<{ id: number; text: string }[]>([]);
  private seq = 0;

  notify(text: string) {
    const id = ++this.seq;
    this.toasts = [...this.toasts, { id, text: String(text) }];
    setTimeout(() => (this.toasts = this.toasts.filter((x) => x.id !== id)), 3500);
  }
}

export const plugins = new Plugins();

/** Bir modüle verilen API. Her modül kendi ad alanında komut/panel/depo alır. */
function makeApi(name: string) {
  const ns = (k: string) => `kuzgun.plugin.${name}.${k}`;
  return Object.freeze({
    version: 1,
    name,
    language: () => language(),
    commands: {
      register(c: { id: string; label: string; icon?: string; run: () => unknown }) {
        register({ id: `plugin.${name}.${c.id}`, icon: c.icon ?? "command", label: () => c.label, run: c.run });
      },
      run: (id: string, arg?: string | number) => runAction(id, arg),
    },
    panels: {
      register(p: { id: string; title: string; icon?: string; render: PluginPanel["render"] }) {
        const key = `${name}.${p.id}`;
        plugins.panels = [...plugins.panels.filter((x) => x.key !== key), { key, plugin: name, title: p.title, icon: p.icon ?? "sliders", render: p.render }];
      },
    },
    tabs: {
      list: (): Tab[] => $state.snapshot(app.tabList) as Tab[],
      active: (): Tab | null => (app.activeTab ? ($state.snapshot(app.activeTab) as Tab) : null),
      open: (url: string, opts: { background?: boolean } = {}) => ipc.tabCreate(url, { activate: !opts.background }),
      navigate: (id: number, url: string) => ipc.tabNavigate(id, url),
      activate: (id: number) => ipc.tabActivate(id),
      close: (id: number) => ipc.tabClose(id),
      onUpdated(cb: (t: Tab) => void) {
        const un = events.on<Tab>("tab-updated", cb);
        return () => void un.then((f) => f());
      },
      onActiveChanged(cb: () => void) {
        const un = events.on("active-changed", () => cb());
        return () => void un.then((f) => f());
      },
    },
    /** Chrome DevTools Protocol çağrısı (ör. "Runtime.evaluate"). */
    cdp: <T = unknown>(tabId: number, method: string, params: object = {}) => ipc.cdpCall<T>(tabId, method, params),
    storage: {
      get: (k: string): string | null => localStorage.getItem(ns(k)),
      set: (k: string, v: string) => localStorage.setItem(ns(k), String(v)),
      remove: (k: string) => localStorage.removeItem(ns(k)),
    },
    notify: (text: string) => plugins.notify(text),
  });
}

async function loadOne(name: string) {
  try {
    const code = await ipc.pluginCode(name);
    const url = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
    try {
      const mod = await import(/* @vite-ignore */ url);
      const activate = mod.activate ?? mod.default;
      if (typeof activate !== "function") throw new Error("activate(kuzgun) dışa aktarılmamış");
      await activate(makeApi(name));
      plugins.loaded = [...plugins.loaded, name];
      delete plugins.errors[name];
    } finally {
      URL.revokeObjectURL(url);
    }
  } catch (e) {
    plugins.errors[name] = String(e);
    console.error(`[Kuzgun modülü: ${name}]`, e);
  }
}

/** Açılışta etkin modülleri yükler. */
export async function loadPlugins() {
  const list = await ipc.pluginsList().catch(() => []);
  for (const p of list.filter((p) => p.enabled)) await loadOne(p.name);
}

/** Ayarlardan etkinleştirildiğinde hemen yükle (kapatmak yeniden başlatma ister). */
export async function enablePlugin(name: string) {
  await ipc.pluginSetEnabled(name, true);
  if (!plugins.loaded.includes(name)) await loadOne(name);
}
