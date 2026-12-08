import { ipc } from "./ipc";
import { app } from "./store.svelte";

const MIME = "application/x-kuzgun-tab";

export function tabDragStart(id: number) {
  return (e: DragEvent) => {
    e.dataTransfer?.setData(MIME, String(id));
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
  };
}

export function tabDrop(targetId: number) {
  return (e: DragEvent) => {
    e.preventDefault();
    const raw = e.dataTransfer?.getData(MIME);
    if (!raw) return;
    const id = Number(raw);
    if (id === targetId) return;
    const index = app.tabList.findIndex((t) => t.id === targetId);
    const dragged = app.tabs[id];
    const target = app.tabs[targetId];
    // Sabitli ↔ sabitsiz arasında sürükleme sabitleme durumunu da değiştirir.
    if (dragged && target && dragged.pinned !== target.pinned) ipc.tabPin(id, target.pinned);
    if (index >= 0) ipc.tabMove(id, index);
  };
}
