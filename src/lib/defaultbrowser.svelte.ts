// Varsayılan tarayıcı: durum, açılışta sorma şeridi ve Windows Ayarlar'da seçilmesini bekleme.
import { ipc } from "./ipc";
import { notify } from "./notify.svelte";
import { t } from "./i18n.svelte";
import type { Config } from "./types";

class DefaultBrowser {
  status = $state<{ registered: boolean; is_default: boolean } | null>(null);
  /** Açılış şeridi görünsün mü? */
  bar = $state(false);
  /** Windows Ayarlar açıldı, kullanıcının seçmesi bekleniyor. */
  waiting = $state(false);
  private poll = 0;

  async refresh() {
    this.status = await ipc.defaultBrowserStatus().catch(() => null);
    return this.status;
  }

  startupCheck(cfg: Config) {
    if (!cfg.general.ask_default_browser) return;
    setTimeout(async () => {
      const s = await this.refresh();
      if (s && !s.is_default) this.bar = true;
    }, 4000);
  }

  async make() {
    try {
      await ipc.defaultBrowserMake();
    } catch (e) {
      notify(String(e), 6000);
      return;
    }
    this.waiting = true;
    clearInterval(this.poll);
    let n = 0;
    this.poll = window.setInterval(async () => {
      const s = await this.refresh();
      if (s?.is_default) {
        clearInterval(this.poll);
        this.waiting = false;
        this.bar = false;
        notify(t("db.done"), 5000);
      } else if (++n > 90) {
        clearInterval(this.poll);
        this.waiting = false;
      }
    }, 2000);
  }

  later() {
    this.bar = false;
    this.waiting = false;
  }

  never() {
    this.later();
    void ipc.setConfigValue("general.ask_default_browser", false);
  }
}

export const defaultBrowser = new DefaultBrowser();
