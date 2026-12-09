// Eylem kayıt defteri: kısayollar, komut paleti ve (ileride) eklenti API'si buradan geçer.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ipc } from "./ipc";
import { app } from "./store.svelte";
import { t } from "./i18n.svelte";
import { BOOKMARKS_URL, HISTORY_URL, SETTINGS_URL, isInternal, NEWTAB_URL, resolveInput } from "./url";
import { termPanel } from "./term.svelte";
import { BUILTIN_THEMES } from "./theme";
import { tools, type Panel } from "./tools.svelte";

export interface Action {
  id: string;
  label: () => string;
  icon?: string;
  /** Palette'te gösterilmesin (ör. tab.goto.3 gibi sayısal varyantlar). */
  hidden?: boolean;
  run: (arg?: string | number) => unknown;
}

const registry = new Map<string, Action>();

export function register(a: Action) {
  registry.set(a.id, a);
}

export function allActions(): Action[] {
  return [...registry.values()];
}

export async function runAction(id: string, arg?: string | number) {
  const a = registry.get(id);
  if (!a) {
    console.warn("bilinmeyen eylem:", id);
    return;
  }
  try {
    await a.run(arg);
  } catch (e) {
    console.error(`eylem başarısız: ${id}`, e);
  }
}

const cur = () => app.activeTab;
const withTab = (fn: (id: number) => unknown) => () => {
  const tab = cur();
  if (tab) return fn(tab.id);
};

function cycleTab(dir: 1 | -1) {
  const list = app.tabList;
  if (!list.length) return;
  const i = list.findIndex((x) => x.id === cur()?.id);
  const next = list[(i + dir + list.length) % list.length];
  return ipc.tabActivate(next.id);
}

function cycleWorkspace(dir: 1 | -1) {
  const ws = app.workspaces;
  const i = ws.findIndex((w) => w.id === app.activeWorkspace);
  const next = ws[(i + dir + ws.length) % ws.length];
  if (next) return ipc.workspaceActivate(next.id);
}

/** İç sayfayı (geçmiş, yer imleri) açar: zaten açıksa ona geçer. */
function openInternal(url: string) {
  const existing = app.tabList.find((x) => x.url === url);
  if (existing) return ipc.tabActivate(existing.id);
  const tab = cur();
  if (tab?.url === NEWTAB_URL) return ipc.tabNavigate(tab.id, url);
  return ipc.tabCreate(url, { activate: true });
}

async function toggleBookmark() {
  const tab = cur();
  if (!tab || isInternal(tab.url)) return;
  if (await ipc.bookmarkIs(tab.url)) await ipc.bookmarkRemove({ url: tab.url });
  else await ipc.bookmarkAdd(tab.url, tab.title || tab.url);
  app.bookmarksVersion++;
}

export function openInput(input: string, newTab: boolean) {
  const url = resolveInput(input, app.config, app.netMode);
  const tab = cur();
  if (!newTab && tab) return ipc.tabNavigate(tab.id, url);
  return ipc.tabCreate(url, { activate: true });
}

const WS_COLORS = ["#7c8cff", "#ff7c9c", "#5ad1a0", "#ffb35c", "#b38cff", "#5cc8ff"];

export function registerBuiltins() {
  const A = (id: string, icon: string, run: Action["run"], hidden = false) =>
    register({ id, icon, run, hidden, label: () => t(id) });

  A("tab.new", "plus", () => ipc.tabCreate(null, { activate: true }));
  A("tab.close", "x", withTab((id) => ipc.tabClose(id)));
  A("tab.reopen", "rotate-ccw", () => ipc.tabReopen());
  A("tab.next", "chevron-right", () => cycleTab(1));
  A("tab.prev", "chevron-left", () => cycleTab(-1));
  A("tab.duplicate", "copy", withTab((id) => ipc.tabDuplicate(id)));
  A("tab.pin", "pin", withTab((id) => ipc.tabPin(id, !app.tabs[id].pinned)));
  A("tab.mute", "volume", withTab((id) => ipc.tabMute(id, !app.tabs[id].muted)));
  A("tab.reload", "refresh", withTab((id) => ipc.tabReload(id)));
  A("tab.hard_reload", "refresh", withTab((id) => ipc.tabReload(id, true)));
  A("tab.suspend", "moon", withTab((id) => ipc.tabSuspend(id)));
  A("nav.back", "arrow-left", withTab((id) => ipc.tabBack(id)));
  A("nav.forward", "arrow-right", withTab((id) => ipc.tabForward(id)));
  A("nav.stop", "x", withTab((id) => ipc.tabStop(id)));
  A("devtools.open", "code", withTab((id) => ipc.tabDevtools(id)));
  A("zoom.in", "zoom-in", withTab((id) => ipc.tabZoom(id, 0.1)));
  A("zoom.out", "zoom-out", withTab((id) => ipc.tabZoom(id, -0.1)));
  A("zoom.reset", "search", withTab((id) => ipc.tabZoom(id, null)));
  A("address.focus", "search", async () => {
    await ipc.focusShell();
    app.focusAddress++;
  });
  A("palette.open", "command", () => openPalette());
  A("sidebar.toggle", "sidebar", () => {
    app.sidebarHidden = !app.sidebarHidden;
  });
  A("layout.toggle_tabs", "columns", () =>
    ipc.setConfigValue("layout.tabs", app.config?.layout.tabs === "vertical" ? "horizontal" : "vertical"),
  );
  A("layout.toggle_side", "columns", () =>
    ipc.setConfigValue("layout.sidebar_position", app.config?.layout.sidebar_position === "left" ? "right" : "left"),
  );
  A("lang.switch", "globe", () =>
    ipc.setConfigValue("general.language", app.config?.general.language === "tr" ? "en" : "tr"),
  );
  A("workspace.next", "chevron-down", () => cycleWorkspace(1));
  A("workspace.prev", "chevron-up", () => cycleWorkspace(-1));
  A("workspace.new", "folder-plus", async () => {
    const n = app.workspaces.length + 1;
    const ws = await ipc.workspaceCreate(t("workspace.new_name", { n }), WS_COLORS[n % WS_COLORS.length], "●");
    await ipc.workspaceActivate(ws.id);
  });
  A("workspace.color", "palette", () => {
    const ws = app.workspace;
    if (!ws) return;
    const i = WS_COLORS.indexOf(ws.color);
    return ipc.workspaceUpdate({ ...ws, color: WS_COLORS[(i + 1) % WS_COLORS.length] });
  });
  A("workspace.delete", "trash", () => {
    if (app.workspaces.length > 1) return ipc.workspaceDelete(app.activeWorkspace);
  });
  A("settings.open", "settings", () => openInternal(SETTINGS_URL));
  A("kali.open", "terminal", () => termPanel.toggle());
  A("settings.file", "code", () => ipc.openConfigFile());
  A("bookmark.toggle", "star", () => toggleBookmark());

  // Ağ modu (aktif çalışma alanı için)
  for (const [mode, icon] of [["direct", "globe"], ["antidpi", "shield"], ["tor", "onion"], ["wireguard", "lock"], ["proxy", "plug"]] as const) {
    register({
      id: `net.${mode}`,
      icon,
      label: () => t("net.set", { mode: t(`net.mode.${mode}`) }),
      run: () => ipc.workspaceSetNetwork(app.activeWorkspace, mode),
    });
  }
  A("net.tor_identity", "refresh", () => ipc.torNewIdentity(app.activeWorkspace));
  register({
    id: "workspace.ephemeral",
    icon: "clock",
    label: () => t(app.workspace?.ephemeral ? "workspace.make_persistent" : "workspace.make_ephemeral"),
    run: () => ipc.workspaceSetEphemeral(app.activeWorkspace, !app.workspace?.ephemeral),
  });
  register({
    id: "adblock.toggle_site",
    icon: "shield",
    label: () => t("adblock.toggle_site"),
    run: async () => {
      const tab = cur();
      if (tab && !isInternal(tab.url)) {
        await ipc.adblockToggleSite(tab.url);
        await ipc.tabReload(tab.id);
      }
    },
  });
  A("adblock.update", "download", () => ipc.adblockUpdate());

  // Bölünmüş görünüm
  A("split.add_next", "columns", () => {
    const list = app.tabList.filter((x) => !isInternal(x.url));
    const inSplit = new Set(app.split?.tabs ?? []);
    const i = list.findIndex((x) => x.id === cur()?.id);
    const next = [...list.slice(i + 1), ...list.slice(0, Math.max(i, 0))].find((x) => !inSplit.has(x.id) && x.id !== cur()?.id);
    if (next) return ipc.splitAdd(next.id);
  });
  A("split.remove_current", "x", withTab((id) => ipc.splitRemove(id)));
  A("split.close", "x", () => ipc.splitClear());
  for (const l of ["columns", "rows", "grid"] as const) {
    register({ id: `split.layout.${l}`, icon: "columns", label: () => t("split.layout", { name: t(`split.${l}`) }), run: () => ipc.splitLayout(l) });
  }
  register({ id: "split.add", hidden: true, label: () => "", run: (id) => ipc.splitAdd(Number(id)) });

  // Siber araçlar paneli
  A("tools.toggle", "sliders", () => tools.toggle());
  for (const [p, icon] of [["network", "activity"], ["repeater", "repeat"], ["storage", "database"], ["cert", "lock"], ["decoder", "code"], ["rules", "sliders"], ["scripts", "script"]] as const) {
    register({ id: `tools.${p}`, icon, label: () => t("tools.open_panel", { name: t(`tools.${p}`) }), run: () => tools.toggle(p as Panel) });
  }
  A("history.open", "clock", () => openInternal(HISTORY_URL));
  A("bookmarks.open", "star", () => openInternal(BOOKMARKS_URL));
  A("settings.data_dir", "folder", () => ipc.openDataDir());
  A("tab.last", "chevrons-right", () => {
    const l = app.tabList;
    if (l.length) return ipc.tabActivate(l[l.length - 1].id);
  }, true);

  for (let n = 1; n <= 9; n++) {
    register({
      id: `tab.goto.${n}`, hidden: true, label: () => t("tab.goto", { n }),
      run: () => {
        const tab = app.tabList[n - 1];
        if (tab) return ipc.tabActivate(tab.id);
      },
    });
    register({
      id: `workspace.goto.${n}`, hidden: true, label: () => t("workspace.goto", { n }),
      run: () => {
        const ws = app.workspaces[n - 1];
        if (ws) return ipc.workspaceActivate(ws.id);
      },
    });
  }

  // Parametreli eylemler (palette öğeleri tarafından kullanılır).
  register({ id: "tab.activate", hidden: true, label: () => "", run: (id) => ipc.tabActivate(Number(id)) });
  register({ id: "workspace.activate", hidden: true, label: () => "", run: (id) => ipc.workspaceActivate(String(id)) });
  register({ id: "open.current", hidden: true, label: () => "", run: (q) => openInput(String(q), false) });
  register({ id: "open.new", hidden: true, label: () => "", run: (q) => openInput(String(q), true) });
  // Yeni sekme / iç sayfadaysak orada aç, değilse yeni sekmede.
  register({
    id: "open.smart",
    hidden: true,
    label: () => "",
    run: (q) => openInput(String(q), !!cur() && !isInternal(cur()!.url)),
  });
  register({ id: "theme.set", hidden: true, label: () => "", run: (name) => ipc.setConfigValue("appearance.theme", String(name)) });

  // Pencere
  const win = getCurrentWindow();
  register({ id: "window.minimize", hidden: true, label: () => t("window.minimize"), run: () => win.minimize() });
  register({ id: "window.maximize", hidden: true, label: () => t("window.maximize"), run: () => win.toggleMaximize() });
  register({ id: "window.close", hidden: true, label: () => t("window.close"), run: () => win.close() });
}

/** Tema adlarını (dahili + kullanıcı) döndürür. */
export async function themeNames(): Promise<string[]> {
  const user = await ipc.listUserThemes().catch(() => [] as string[]);
  return [...Object.keys(BUILTIN_THEMES), ...user.filter((u) => !(u in BUILTIN_THEMES))];
}

// palette.ts tarafından doldurulur (döngüsel import'u önlemek için geç bağlanır).
let paletteOpener: () => unknown = () => {};
export function setPaletteOpener(fn: () => unknown) {
  paletteOpener = fn;
}
function openPalette() {
  return paletteOpener();
}
