export type TabState = "active" | "background" | "suspended" | "discarded" | "internal";

export interface Tab {
  id: number;
  workspace: string;
  url: string;
  title: string;
  favicon: string | null;
  loading: boolean;
  canBack: boolean;
  canForward: boolean;
  state: TabState;
  pinned: boolean;
  audible: boolean;
  muted: boolean;
  blocked: number;
}

export type NetMode = "direct" | "antidpi" | "tor" | "wireguard" | "proxy";

export interface TorStatus {
  state: "off" | "starting" | "ready" | "error";
  progress: number;
  message: string;
}

export interface WgStatus {
  state: "off" | "connecting" | "ready" | "error";
  message: string;
}

export interface Workspace {
  id: string;
  name: string;
  color: string;
  icon: string;
  network: NetMode | "";
  ephemeral: boolean;
  proxyUrl: string;
  trustProxyCert: boolean;
}

export interface PluginInfo {
  name: string;
  description: string;
  enabled: boolean;
}

export interface UserScript {
  file: string;
  name: string;
  kind: "js" | "css";
  matches: string[];
  excludes: string[];
  runAt: string;
  noframes: boolean;
  enabled: boolean;
}

export interface ExtInfo {
  id: string;
  name: string;
  enabled: boolean;
  path: string | null;
  page: string | null;
}

export interface HeaderRule {
  enabled: boolean;
  host: string;
  action: "set" | "remove";
  name: string;
  value: string;
}

export interface RepeatRequest {
  method: string;
  url: string;
  headers: [string, string][];
  body: string | null;
  insecure: boolean;
}

export interface RepeatResponse {
  status: number;
  statusText: string;
  version: string;
  headers: [string, string][];
  body: string;
  bodyTruncated: boolean;
  size: number;
  elapsedMs: number;
}

export interface Snapshot {
  workspaces: Workspace[];
  activeWorkspace: string;
  tabs: Tab[];
  order: Record<string, number[]>;
  active: Record<string, number | null>;
  splits: Record<string, Split>;
}

export interface Split {
  tabs: number[];
  layout: "columns" | "rows" | "grid";
}

export interface Shot {
  data: string | null;
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface NewTabShortcut {
  name: string;
  url: string;
}

export interface Config {
  general: {
    ask_default_browser: boolean;
    language: "tr" | "en";
    search_engine: string;
    homepage: string;
    restore_session: boolean;
    save_passwords: boolean;
    autofill: boolean;
  };
  search: { tor_engine: string; shortcuts: Record<string, string> };
  updates: { auto_check: boolean; endpoint: string };
  appearance: {
    theme: string;
    backdrop: "mica" | "acrylic" | "tabbed" | "none";
    accent: string;
    radius: number;
    content_radius: number;
    font_family: string;
    font_size: number;
    density: "compact" | "comfortable";
    animations: boolean;
    custom_css: string;
  };
  layout: {
    tabs: "vertical" | "horizontal";
    sidebar_position: "left" | "right";
    sidebar_width: number;
    content_margin: number;
    show_nav_buttons: boolean;
    show_address_bar: boolean;
  };
  performance: {
    suspend_after_secs: number;
    discard_after_secs: number;
    low_memory_background: boolean;
    keep_audible_awake: boolean;
  };
  newtab: { show_clock: boolean; shortcuts: NewTabShortcut[] };
  network: {
    default_mode: NetMode;
    fast_direct: boolean;
    doh: boolean;
    doh_servers: string[];
    antidpi_method: string;
    upstream_proxy: string;
    wireguard_config: string;
  };
  extensions: { paths: string[] };
  plugins: { enabled: string[] };
  privacy: {
    adblock: boolean;
    adblock_lists: string[];
    adblock_allowlist: string[];
    tracking_prevention: string;
    fingerprint_noise: boolean;
    block_webrtc_leak: boolean;
    encrypt_data: boolean;
    history_days: number;
  };
  keybindings: Record<string, string>;
}

/** Komut paleti katmanına gönderilen veri. */
export interface PaletteItem {
  id: string;
  kind: "action" | "tab" | "open" | "search" | "workspace" | "history" | "bookmark";
  label: string;
  detail?: string;
  icon?: string;
  favicon?: string | null;
  keys?: string;
  /** Seçildiğinde kabukta çalıştırılacak eylem ve argümanı. */
  action: string;
  arg?: string | number;
}

export interface Suggestion {
  url: string;
  title: string;
  kind: "bookmark" | "history";
}

export interface HistoryEntry {
  id: number;
  url: string;
  title: string;
  visitCount: number;
  lastVisit: number;
}

export interface Bookmark {
  id: number;
  url: string;
  title: string;
  folder: string;
  created: number;
}

export interface ImportResult {
  profile: string;
  bookmarks: number;
  history: number;
  warnings: string[];
}
