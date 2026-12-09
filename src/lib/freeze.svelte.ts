// İçerik sayfası yerel bir penceredir; kabuk onun üstüne çizemez. Palet veya açılır liste gösterirken:
// 1) sayfanın anlık görüntüsünü al, 2) görüntüyü içerik kutusuna yerleştir, 3) yerel pencereyi gizle.
// Böylece kabuk tüm pencereye özgürce çizer ve kullanıcı arkada sayfayı görmeye devam eder.
// Birden fazla bileşen aynı anda isteyebilir (palet + adres önerileri): sayaçla yönetilir.
import { tick } from "svelte";
import { ipc } from "./ipc";
import { app } from "./store.svelte";
import { isInternal } from "./url";

import type { Shot } from "./types";

class Freeze {
  /** Görünür bölmelerin görüntüleri (bölünmüş görünümde birden fazla). */
  shots = $state<Shot[]>([]);
  private count = 0;
  private frozen = false;

  async hold() {
    this.count++;
    if (this.count > 1) return;
    const tab = app.activeTab;
    if (!tab || isInternal(tab.url) || tab.state === "discarded") return;

    const shots = await ipc.contentCapture().catch(() => [] as Shot[]);
    if (this.count === 0) return;
    if (shots.some((s) => s.data)) {
      this.shots = shots;
      await tick();
      await Promise.all([...document.querySelectorAll<HTMLImageElement>("img.k-snapshot")].map((i) => i.decode().catch(() => {})));
    }
    if (this.count === 0) {
      this.shots = [];
      return;
    }
    this.frozen = true;
    await ipc.setFrozen(true);
  }

  async release() {
    if (this.count === 0) return;
    this.count--;
    if (this.count > 0) return;
    if (this.frozen) {
      this.frozen = false;
      await ipc.setFrozen(false);
    }
    this.shots = [];
  }
}

export const freeze = new Freeze();
