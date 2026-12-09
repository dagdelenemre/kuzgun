// Komut paleti: kabuğun içinde çizilir. Açılırken içerik sayfası "dondurulur" (bkz. freeze.svelte.ts).
import { ipc } from "./ipc";
import { app } from "./store.svelte";
import { t } from "./i18n.svelte";
import { allActions, runAction, setPaletteOpener, themeNames } from "./actions";
import { freeze } from "./freeze.svelte";
import { prettyKeysFor } from "./keys";
import { hostOf, internalIcon, internalTitle, isInternal } from "./url";
import type { PaletteItem } from "./types";

async function buildItems(): Promise<PaletteItem[]> {
  const cfg = app.config!;
  const items: PaletteItem[] = [];

  for (const ws of app.workspaces) {
    for (const id of app.order[ws.id] ?? []) {
      const tab = app.tabs[id];
      if (!tab) continue;
      const internal = isInternal(tab.url);
      items.push({
        id: `tab:${id}`,
        kind: "tab",
        label: internal ? internalTitle(tab.url) : tab.title || tab.url,
        detail: (ws.id !== app.activeWorkspace ? `${ws.name} · ` : "") + (internal ? "" : hostOf(tab.url)),
        favicon: tab.favicon,
        icon: internal ? internalIcon(tab.url) : undefined,
        action: "tab.activate",
        arg: id,
      });
    }
  }

  for (const a of allActions()) {
    if (a.hidden) continue;
    items.push({
      id: `action:${a.id}`,
      kind: "action",
      label: a.label(),
      icon: a.icon,
      keys: prettyKeysFor(a.id, cfg.keybindings),
      action: a.id,
    });
  }

  // Aktif sekmenin yanına bölünecek sekmeler.
  const active = app.activeTab;
  if (active && !isInternal(active.url)) {
    const inSplit = new Set(app.split?.tabs ?? []);
    for (const tab of app.tabList) {
      if (tab.id === active.id || inSplit.has(tab.id) || isInternal(tab.url)) continue;
      items.push({
        id: `split:${tab.id}`,
        kind: "action",
        label: t("split.with", { title: tab.title || hostOf(tab.url) }),
        favicon: tab.favicon,
        icon: "columns",
        action: "split.add",
        arg: tab.id,
      });
    }
  }

  for (const ws of app.workspaces) {
    if (ws.id === app.activeWorkspace) continue;
    items.push({
      id: `ws:${ws.id}`,
      kind: "workspace",
      label: t("workspace.switch", { name: ws.name }),
      icon: "layers",
      action: "workspace.activate",
      arg: ws.id,
    });
  }

  for (const name of await themeNames()) {
    items.push({
      id: `theme:${name}`,
      kind: "action",
      label: t("theme.switch", { name }),
      icon: "palette",
      action: "theme.set",
      arg: name,
    });
  }
  return items;
}

/** Yazılan metne göre geçmiş ve yer imlerinden öneriler. */
export async function searchLibrary(q: string): Promise<PaletteItem[]> {
  if (q.trim().length < 2) return [];
  const rows = await ipc.suggest(q, 8).catch(() => []);
  return rows.map((r) => ({
    id: `${r.kind}:${r.url}`,
    kind: r.kind,
    label: r.title || hostOf(r.url),
    detail: r.url,
    icon: r.kind === "bookmark" ? "star" : "clock",
    action: "open.smart",
    arg: r.url,
  }));
}

let opening = false;

export async function openPalette(query = "") {
  if (app.palette || opening) return;
  opening = true;
  try {
    const [items] = await Promise.all([buildItems(), freeze.hold()]);
    // Kısayol sayfa odaktayken basıldıysa klavye odağı hâlâ (gizlenen) sayfadadır: kabuğa al.
    await ipc.focusShell();
    app.palette = { items, query };
  } finally {
    opening = false;
  }
}

export async function closePalette(choice?: PaletteItem) {
  if (!app.palette) return;
  app.palette = null;
  await freeze.release();
  if (choice) await runAction(choice.action, choice.arg);
  else await ipc.focusContent();
}

export function initPalette() {
  setPaletteOpener(() => openPalette());
}
