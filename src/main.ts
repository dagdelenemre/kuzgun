import { mount } from "svelte";
import "./styles/base.css";
import App from "./App.svelte";

document.documentElement.dataset.view = "shell";
export default mount(App, { target: document.getElementById("app")! });

// Kabukta tarayıcının varsayılan sağ tık menüsünü kapat (kendi menülerimiz var).
window.addEventListener("contextmenu", (e) => {
  const el = e.target as HTMLElement;
  if (!el.closest("input, textarea, [contenteditable]")) e.preventDefault();
});
