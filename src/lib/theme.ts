// Görünüm: config.appearance → CSS değişkenleri + tema CSS'i + kullanıcı CSS'i.
// Temalar yalnızca CSS değişkenlerini ve isterse herhangi bir seçiciyi ezer.
import { isLinux } from "./platform";
import type { Config } from "./types";
import { ipc } from "./ipc";
import glass from "../themes/glass.css?raw";
import terminal from "../themes/terminal.css?raw";
import minimal from "../themes/minimal.css?raw";

export const BUILTIN_THEMES: Record<string, string> = { glass, terminal, minimal };

function styleEl(id: string): HTMLStyleElement {
  let el = document.getElementById(id) as HTMLStyleElement | null;
  if (!el) {
    el = document.createElement("style");
    el.id = id;
    document.head.appendChild(el);
  }
  return el;
}

let lastBackdrop = "";

export async function applyAppearance(cfg: Config) {
  const a = cfg.appearance;
  const root = document.documentElement;
  root.style.setProperty("--k-accent", a.accent);
  root.style.setProperty("--k-radius", `${a.radius}px`);
  root.style.setProperty("--k-content-radius", `${a.content_radius}px`);
  root.style.setProperty("--k-font", a.font_family);
  root.style.setProperty("--k-font-size", `${a.font_size}px`);
  root.style.setProperty("--k-sidebar-width", `${cfg.layout.sidebar_width}px`);
  root.style.setProperty("--k-content-margin", `${cfg.layout.content_margin}px`);
  root.dataset.density = a.density;
  root.dataset.animations = String(a.animations);
  root.dataset.backdrop = isLinux ? "none" : a.backdrop;
  root.dataset.theme = a.theme;

  let css = BUILTIN_THEMES[a.theme];
  if (css === undefined) css = (await ipc.userTheme(a.theme).catch(() => null)) ?? glass;
  styleEl("k-theme").textContent = css;
  styleEl("k-user-css").textContent = a.custom_css ?? "";

  // Pencere arka plan efekti yalnızca kabukta ve değiştiğinde uygulanır.
  if (!isLinux && root.dataset.view === "shell" && a.backdrop !== lastBackdrop) {
    lastBackdrop = a.backdrop;
    ipc.applyBackdrop(a.backdrop).catch(() => {});
  }
}
