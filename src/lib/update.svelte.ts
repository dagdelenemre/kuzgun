// Güncelleme durumu: açılışta (izin verildiyse) denetler, bulursa üstte tek tıklık bir şerit gösterir.
// Kurulum yalnızca kullanıcı onayıyla (şeritteki ya da Ayarlar'daki düğme).
import { listen } from "@tauri-apps/api/event";
import { ipc } from "./ipc";
import { notify } from "./notify.svelte";
import { t } from "./i18n.svelte";
import type { Config } from "./types";

type State = "idle" | "checking" | "none" | "available" | "installing" | "error";

class Updates {
  state = $state<State>("idle");
  current = $state("");
  version = $state("");
  notes = $state<string | null>(null);
  error = $state("");
  progress = $state(0);
  /** Üstteki "yeni sürüm hazır" şeridi. */
  bar = $state(false);

  async check(silent = false) {
    this.state = "checking";
    try {
      const r = await ipc.updateCheck();
      this.current = r.current;
      if (r.available) {
        this.state = "available";
        this.version = r.available.version;
        this.notes = r.available.notes;
        this.bar = true;
      } else {
        this.state = "none";
      }
    } catch (e) {
      this.error = String(e);
      this.state = silent ? "idle" : "error";
    }
  }

  async install() {
    this.bar = true;
    this.state = "installing";
    this.progress = 0;
    const off = await listen<{ done: number; total: number | null }>("update-progress", (e) => {
      if (e.payload.total) this.progress = e.payload.done / e.payload.total;
    });
    try {
      await ipc.updateInstall();
    } catch (e) {
      this.error = String(e);
      this.state = "error";
      notify(updateErrorText(this.error), 8000);
    } finally {
      off();
    }
  }
}

export const updates = new Updates();

/** Açılıştan biraz sonra sessizce denetle (sayfa yüklemeleriyle yarışmasın). */
export function scheduleStartupCheck(cfg: Config) {
  if (!cfg.updates.auto_check || !cfg.updates.endpoint.trim()) return;
  setTimeout(() => updates.check(true), 8000);
}

export function updateErrorText(err: string): string {
  if (err.includes("no_endpoint")) return t("update.no_endpoint");
  if (err.includes("https_only")) return t("update.https_only");
  return err;
}
