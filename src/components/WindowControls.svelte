<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";

  const win = getCurrentWindow();

  onMount(() => {
    const sync = async () => (app.maximized = await win.isMaximized());
    sync();
    const un = win.onResized(sync);
    return () => {
      un.then((f) => f());
    };
  });
</script>

<!-- Windows 11'in kendi glif yazı tipiyle (Segoe Fluent Icons) çizilen pencere düğmeleri -->
<div class="controls">
  <button class="wc" title={t("window.minimize")} onclick={() => win.minimize()}>&#xE921;</button>
  <button class="wc" title={t(app.maximized ? "window.restore" : "window.maximize")} onclick={() => win.toggleMaximize()}>
    {@html app.maximized ? "&#xE923;" : "&#xE922;"}
  </button>
  <button class="wc close" title={t("window.close")} onclick={() => win.close()}>&#xE8BB;</button>
</div>

<style>
  .controls {
    display: flex;
    align-self: stretch;
    flex: none;
  }
  .wc {
    width: 46px;
    height: 100%;
    min-height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    background: transparent;
    color: var(--k-text);
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    transition: background var(--k-anim);
  }
  .wc:hover {
    background: var(--k-hover);
  }
  .wc.close:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
