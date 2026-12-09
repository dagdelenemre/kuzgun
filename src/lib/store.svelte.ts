// Kabuğun tek doğruluk kaynağı. Rust olayları buraya akar, bileşenler buradan okur.
import { ipc, events } from "./ipc";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { setLanguage, t } from "./i18n.svelte";
import { notify } from "./notify.svelte";
import { scheduleStartupCheck } from "./update.svelte";
import { defaultBrowser } from "./defaultbrowser.svelte";
import { applyAppearance } from "./theme";
import type { Config, NetMode, PaletteItem, Snapshot, Split, Tab, TorStatus, WgStatus, Workspace } from "./types";

class AppStore {
  config = $state<Config | null>(null);
  workspaces = $state<Workspace[]>([]);
  activeWorkspace = $state<string>("");
  tabs = $state<Record<number, Tab>>({});
  order = $state<Record<string, number[]>>({});
  active = $state<Record<string, number | null>>({});
  sidebarHidden = $state(false);
  maximized = $state(false);
  /** Adres çubuğuna odak isteği sayacı (her artışta odaklanır). */
  focusAddress = $state(0);
  /** Açık komut paleti (null = kapalı). */
  palette = $state<{ items: PaletteItem[]; query: string } | null>(null);
  /** Yer imi değişince artar; yıldız düğmesi ve kütüphane sayfası yeniden sorgular. */
  bookmarksVersion = $state(0);
  splits = $state<Record<string, Split>>({});
  /** Son ağ yolu hatası (rozet kısa süre kırmızı yanar). */
  netError = $state<{ workspace: string; message: string } | null>(null);
  private netErrorTimer = 0;

  flagNetError(workspace: string, message: string) {
    this.netError = { workspace, message };
    clearTimeout(this.netErrorTimer);
    this.netErrorTimer = window.setTimeout(() => (this.netError = null), 10000);
  }

  /** Aktif alanın bölünmüş görünümü (yoksa null). */
  get split(): Split | null {
    return this.splits[this.activeWorkspace] ?? null;
  }
  tor = $state<TorStatus>({ state: "off", progress: 0, message: "" });
  wg = $state<WgStatus>({ state: "off", message: "" });

  /** Aktif alanın etkin ağ modu (alanın kendi modu yoksa config varsayılanı). */
  get netMode(): NetMode {
    return (this.workspace?.network || this.config?.network.default_mode || "direct") as NetMode;
  }

  get workspace(): Workspace | undefined {
    return this.workspaces.find((w) => w.id === this.activeWorkspace);
  }
  get tabList(): Tab[] {
    return (this.order[this.activeWorkspace] ?? []).map((id) => this.tabs[id]).filter(Boolean);
  }
  get pinned(): Tab[] {
    return this.tabList.filter((t) => t.pinned);
  }
  get unpinned(): Tab[] {
    return this.tabList.filter((t) => !t.pinned);
  }
  get activeTab(): Tab | null {
    const id = this.active[this.activeWorkspace];
    return id != null ? (this.tabs[id] ?? null) : null;
  }

  private applySnapshot(s: Snapshot) {
    this.workspaces = s.workspaces;
    this.activeWorkspace = s.activeWorkspace;
    this.tabs = Object.fromEntries(s.tabs.map((t) => [t.id, t]));
    this.order = s.order;
    this.active = s.active;
    this.splits = s.splits ?? {};
  }

  /** Durumu yükler ve Rust olaylarına abone olur; aboneliği bitiren fonksiyonları döndürür. */
  async init(): Promise<UnlistenFn[]> {
    const [cfg, snap, net] = await Promise.all([ipc.config(), ipc.snapshot(), ipc.netStatus()]);
    this.setConfig(cfg);
    scheduleStartupCheck(cfg);
    defaultBrowser.startupCheck(cfg);
    this.applySnapshot(snap);
    this.tor = net.tor;
    this.wg = net.wg;

    return Promise.all([
      events.on<Config>("config-changed", (c) => this.setConfig(c)),
      events.on<Snapshot>("snapshot", (s) => this.applySnapshot(s)),
      events.on<Tab>("tab-updated", (t) => {
        this.tabs[t.id] = t;
      }),
      events.on<{ id: number }>("tab-closed", ({ id }) => {
        delete this.tabs[id];
      }),
      events.on<{ workspace: string; order: number[] }>("tab-order", ({ workspace, order }) => {
        this.order[workspace] = order;
      }),
      events.on<{ workspace: string; tab: number | null; activeWorkspace: string }>("active-changed", (p) => {
        this.active[p.workspace] = p.tab;
        this.activeWorkspace = p.activeWorkspace;
      }),
      events.on<Workspace[]>("workspaces-changed", (w) => {
        this.workspaces = w;
      }),
      events.on<Record<string, Split>>("splits-changed", (s) => {
        this.splits = s;
      }),
      events.on<{ workspace: string; mode: string; target: string; message: string }>("net-error", (e) => {
        this.flagNetError(e.workspace, e.message);
        const text =
          e.mode === "proxy"
            ? t("net.err_proxy", { target: e.target })
            : e.mode === "tor"
              ? t("net.err_tor", { message: e.message })
              : t("net.err_wg", { message: e.message });
        notify(text, 7000);
      }),
      events.on<TorStatus>("tor-status", (s) => {
        this.tor = s;
      }),
      events.on<WgStatus>("wg-status", (s) => {
        this.wg = s;
      }),
    ]);
  }

  setConfig(c: Config) {
    this.config = c;
    setLanguage(c.general.language);
    applyAppearance(c);
  }
}

export const app = new AppStore();
