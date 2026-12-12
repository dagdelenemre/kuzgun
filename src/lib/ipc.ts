// Rust çekirdeğiyle konuşan tek katman. Komut adları src-tauri/src/commands.rs ile eşleşir.
import { invoke } from "@tauri-apps/api/core";
import { listen, emit, type UnlistenFn } from "@tauri-apps/api/event";
import type { Bookmark, Config, ExtInfo, PluginInfo, Shot, UserScript, HeaderRule, HistoryEntry, RepeatRequest, RepeatResponse, ImportResult, NetMode, Snapshot, Suggestion, Tab, TorStatus, WgStatus, Workspace } from "./types";

export const ipc = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  updateCheck: () =>
    invoke<{ current: string; available: { version: string; notes: string | null; date: string | null } | null }>("update_check"),
  updateInstall: () => invoke<void>("update_install"),
  defaultBrowserStatus: () => invoke<{ registered: boolean; is_default: boolean }>("default_browser_status"),
  defaultBrowserMake: () => invoke<void>("default_browser_make"),
  openLogDir: () => invoke<void>("open_log_dir"),
  termOpen: (kind: string, cols: number, rows: number, workspace: string | null) =>
    invoke<{ id: number; net: string | null }>("term_open", { kind, cols, rows, workspace }),
  kaliNetStatus: () => invoke<boolean>("kali_net_status"),
  kaliEnableMirrored: () => invoke<void>("kali_enable_mirrored"),
  termWrite: (id: number, data: string) => invoke<void>("term_write", { id, data }),
  termResize: (id: number, cols: number, rows: number) => invoke<void>("term_resize", { id, cols, rows }),
  termClose: (id: number) => invoke<void>("term_close", { id }),
  kaliStatus: () => invoke<{ wsl: boolean; installed: boolean; distros: string[] }>("kali_status"),
  /** Linux: eksik terminal araçları ve kurulum betiğinin yolu. */
  toolsStatus: () => invoke<{ missing: string[]; script: string | null }>("tools_status"),
  config: () => invoke<Config>("get_config"),
  setConfigValue: (path: string, value: unknown) => invoke<void>("config_set", { path, value }),
  openConfigFile: () => invoke<void>("config_open_file"),
  openDataDir: () => invoke<void>("open_data_dir"),
  userTheme: (name: string) => invoke<string | null>("read_user_theme", { name }),
  listUserThemes: () => invoke<string[]>("list_user_themes"),

  tabCreate: (url: string | null, opts: { workspace?: string; activate?: boolean; afterActive?: boolean } = {}) =>
    invoke<Tab>("tab_create", {
      url,
      workspace: opts.workspace ?? null,
      activate: opts.activate ?? true,
      afterActive: opts.afterActive ?? false,
    }),
  tabClose: (id: number) => invoke<void>("tab_close", { id }),
  tabReopen: () => invoke<void>("tab_reopen"),
  tabActivate: (id: number) => invoke<void>("tab_activate", { id }),
  tabNavigate: (id: number, url: string) => invoke<void>("tab_navigate", { id, url }),
  tabBack: (id: number) => invoke<void>("tab_back", { id }),
  tabForward: (id: number) => invoke<void>("tab_forward", { id }),
  tabReload: (id: number, hard = false) => invoke<void>("tab_reload", { id, hard }),
  tabStop: (id: number) => invoke<void>("tab_stop", { id }),
  tabMove: (id: number, index: number) => invoke<void>("tab_move", { id, index }),
  tabPin: (id: number, pinned: boolean) => invoke<void>("tab_pin", { id, pinned }),
  tabMute: (id: number, muted: boolean) => invoke<void>("tab_mute", { id, muted }),
  tabDuplicate: (id: number) => invoke<Tab>("tab_duplicate", { id }),
  tabDevtools: (id: number) => invoke<void>("tab_devtools", { id }),
  tabZoom: (id: number, delta: number | null) => invoke<void>("tab_zoom", { id, delta }),
  tabSuspend: (id: number) => invoke<void>("tab_suspend", { id }),

  workspaceCreate: (name: string, color: string, icon: string) =>
    invoke<Workspace>("workspace_create", { name, color, icon }),
  workspaceUpdate: (ws: Workspace) => invoke<void>("workspace_update", { ws }),
  workspaceDelete: (id: string) => invoke<void>("workspace_delete", { id }),
  workspaceActivate: (id: string) => invoke<void>("workspace_activate", { id }),

  setContentBounds: (x: number, y: number, width: number, height: number) =>
    invoke<void>("set_content_bounds", { x, y, width, height }),
  focusContent: () => invoke<void>("focus_content"),
  focusShell: () => invoke<void>("focus_shell"),
  contentCapture: () => invoke<Shot[]>("content_capture"),
  splitAdd: (tab: number) => invoke<void>("split_add", { tab }),
  splitRemove: (tab: number) => invoke<void>("split_remove", { tab }),
  splitClear: () => invoke<void>("split_clear"),
  splitLayout: (layout: string) => invoke<void>("split_layout", { layout }),
  setFrozen: (frozen: boolean) => invoke<void>("content_set_frozen", { frozen }),

  suggest: (query: string, limit = 8) => invoke<Suggestion[]>("suggest", { query, limit }),
  historyList: (query: string, offset: number, limit: number) =>
    invoke<HistoryEntry[]>("history_list", { query, offset, limit }),
  historyDelete: (id: number) => invoke<void>("history_delete", { id }),
  historyClear: () => invoke<void>("history_clear"),
  bookmarkList: (query: string) => invoke<Bookmark[]>("bookmark_list", { query }),
  bookmarkAdd: (url: string, title: string, folder?: string) =>
    invoke<void>("bookmark_add", { url, title, folder: folder ?? null }),
  bookmarkRemove: (by: { id?: number; url?: string }) =>
    invoke<void>("bookmark_remove", { id: by.id ?? null, url: by.url ?? null }),
  bookmarkIs: (url: string) => invoke<boolean>("bookmark_is", { url }),
  braveProfiles: () => invoke<[string, string][]>("brave_profiles"),
  importBrave: (profile?: string) => invoke<ImportResult>("import_brave", { profile: profile ?? null }),
  workspaceSetNetwork: (id: string, mode: NetMode | "") => invoke<void>("workspace_set_network", { id, mode }),
  workspaceSetEphemeral: (id: string, ephemeral: boolean) => invoke<void>("workspace_set_ephemeral", { id, ephemeral }),
  torNewIdentity: (id: string) => invoke<void>("tor_new_identity", { id }),
  netStatus: () => invoke<{ tor: TorStatus; wg: WgStatus }>("net_status"),
  adblockToggleSite: (url: string) => invoke<boolean>("adblock_toggle_site", { url }),
  adblockUpdate: () => invoke<void>("adblock_update"),
  cdpCall: <T = unknown>(tab: number, method: string, params: object = {}) =>
    invoke<string>("cdp_call", { tab, method, params: JSON.stringify(params) }).then((r) => (r ? JSON.parse(r) : {}) as T),
  cdpSubscribe: (tab: number, events: string[], enables: string[]) => invoke<void>("cdp_subscribe", { tab, events, enables }),
  cdpUnsubscribe: (tab: number) => invoke<void>("cdp_unsubscribe", { tab }),
  headerRulesGet: () => invoke<HeaderRule[]>("header_rules_get"),
  headerRulesSet: (rules: HeaderRule[]) => invoke<void>("header_rules_set", { rules }),
  workspaceSetProxy: (id: string, url: string, trust: boolean) => invoke<void>("workspace_set_proxy", { id, url, trust }),
  repeaterSend: (request: RepeatRequest, workspace?: string) =>
    invoke<RepeatResponse>("repeater_send", { request, workspace: workspace ?? null }),
  configSetKeybinding: (combo: string, action: string, old?: string) =>
    invoke<void>("config_set_keybinding", { combo, action, old: old ?? null }),
  pluginsList: () => invoke<PluginInfo[]>("plugins_list"),
  pluginCode: (name: string) => invoke<string>("plugin_code", { name }),
  pluginSetEnabled: (name: string, enabled: boolean) => invoke<void>("plugin_set_enabled", { name, enabled }),
  pluginsOpenDir: () => invoke<void>("plugins_open_dir"),
  scriptsList: () => invoke<UserScript[]>("scripts_list"),
  scriptSetEnabled: (file: string, enabled: boolean) => invoke<void>("script_set_enabled", { file, enabled }),
  scriptCreate: (url: string, kind: "js" | "css") => invoke<string>("script_create", { url, kind }),
  scriptOpen: (file?: string) => invoke<void>("script_open", { file: file ?? null }),
  extensionsList: () => invoke<ExtInfo[]>("extensions_list"),
  extensionAdd: (path: string) => invoke<string>("extension_add", { path }),
  extensionRemove: (by: { id?: string; path?: string }) => invoke<void>("extension_remove", { id: by.id ?? null, path: by.path ?? null }),
  extensionSetEnabled: (id: string, enabled: boolean) => invoke<void>("extension_set_enabled", { id, enabled }),
  applyBackdrop: (kind: string) => invoke<void>("apply_backdrop", { kind }),
  memoryStats: () => invoke<{ live: number; suspended: number; discarded: number }>("memory_stats"),
};

export const events = {
  on<T>(name: string, cb: (payload: T) => void): Promise<UnlistenFn> {
    return listen<T>(name, (e) => cb(e.payload));
  },
  emit,
};
