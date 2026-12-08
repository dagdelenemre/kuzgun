// İçerik sayfası yerel bir penceredir; kabuk onun üstüne çizemez. Palet veya açılır liste gösterirken:
// 1) sayfanın anlık görüntüsünü al, 2) görüntüyü içerik kutusuna yerleştir, 3) yerel pencereyi gizle.
// Böylece kabuk tüm pencereye özgürce çizer ve kullanıcı arkada sayfayı görmeye devam eder.
// Birden fazla bileşen aynı anda isteyebilir (palet + adres önerileri): sayaçla yönetilir.
import { tick } from "svelte";
import { ipc } from "./ipc";
import { app } from "./store.svelte";
import { isInternal } from "./url";

class Freeze {
  snapshot = $state<string | null>(null);
  private count = 0;
  private frozen = false;

  async hold() {
    this.count++;
    if (this.count > 1) return;
    const tab = app.activeTab;
    if (!tab || isInternal(tab.url) || tab.state === "discarded") return;

    const data = await ipc.contentCapture().catch(() => null);
    if (this.count === 0) return;
    if (data) {
      this.snapshot = data;
      await tick();
      const img = document.querySelector<HTMLImageElement>("img.k-snapshot");
      await img?.decode().catch(() => {});
    }
    if (this.count === 0) {
      this.snapshot = null;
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
    this.snapshot = null;
  }
}

export const freeze = new Freeze();
