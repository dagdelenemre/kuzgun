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
}

export interface Workspace {
  id: string;
  name: string;
  color: string;
  icon: string;
}

export interface Snapshot {
  workspaces: Workspace[];
  activeWorkspace: string;
  tabs: Tab[];
  order: Record<string, number[]>;
  active: Record<string, number | null>;
}

export interface NewTabShortcut {
  name: string;
  url: string;
}

export interface Config {
  general: {
    language: "tr" | "en";
    search_engine: string;
    homepage: string;
    restore_session: boolean;
  };
  search: { shortcuts: Record<string, string> };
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
