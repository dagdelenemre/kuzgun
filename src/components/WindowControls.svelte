<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { t } from "../lib/i18n.svelte";
  import { isLinux } from "../lib/platform";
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

<!-- Windows'ta Windows 11'in kendi glif yazı tipiyle (Segoe Fluent Icons) çizilen pencere düğmeleri.
     Linux'ta o yazı tipi olmadığından aynı biçimler SVG ile çizilir. -->
<div class="controls">
  <button class="wc" title={t("window.minimize")} onclick={() => win.minimize()}>
    {#if isLinux}<svg viewBox="0 0 10 10"><path d="M0 5.5h10" /></svg>{:else}&#xE921;{/if}
  </button>
  <button class="wc" title={t(app.maximized ? "window.restore" : "window.maximize")} onclick={() => win.toggleMaximize()}>
    {#if isLinux}
      {#if app.maximized}
        <svg viewBox="0 0 10 10"><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /></svg>
      {:else}
        <svg viewBox="0 0 10 10"><path d="M.5 .5h9v9h-9z" /></svg>
      {/if}
    {:else}
      {@html app.maximized ? "&#xE923;" : "&#xE922;"}
    {/if}
  </button>
  <button class="wc close" title={t("window.close")} onclick={() => win.close()}>
    {#if isLinux}<svg viewBox="0 0 10 10"><path d="M.5 .5l9 9M9.5 .5l-9 9" /></svg>{:else}&#xE8BB;{/if}
  </button>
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
  .wc svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
    shape-rendering: crispEdges;
  }
  .wc:hover {
    background: var(--k-hover);
  }
  .wc.close:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
