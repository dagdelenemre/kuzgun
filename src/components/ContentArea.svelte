<script lang="ts">
  import { onMount } from "svelte";
  import NewTab from "./NewTab.svelte";
  import Library from "./Library.svelte";
  import Settings from "./Settings.svelte";
  import Kali from "./Kali.svelte";
  import { app } from "../lib/store.svelte";
  import { ipc } from "../lib/ipc";
  import { freeze } from "../lib/freeze.svelte";
  import { BOOKMARKS_URL, HISTORY_URL, KALI_URL, SETTINGS_URL, isInternal } from "../lib/url";

  let el: HTMLDivElement;
  let last = "";
  let raf = 0;

  // Yerel içerik penceresi (WebView2) bu kutunun tam üstüne yerleştirilir.
  function sync() {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => {
      const r = el.getBoundingClientRect();
      const key = `${r.x}|${r.y}|${r.width}|${r.height}`;
      if (key === last) return;
      last = key;
      ipc.setContentBounds(r.x, r.y, r.width, r.height);
    });
  }

  onMount(() => {
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    window.addEventListener("resize", sync);
    sync();
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", sync);
    };
  });

  // Yerleşim değişince (kenar çubuğu gizle, sağ/sol) konum değişebilir ama boyut aynı kalabilir.
  $effect(() => {
    void app.sidebarHidden;
    void app.config?.layout;
    sync();
  });

  const url = $derived(app.activeTab?.url ?? "kuzgun:newtab");
  const internal = $derived(isInternal(url));
</script>

<div class="content" bind:this={el}>
  {#if internal}
    {#if url === HISTORY_URL}
      <Library mode="history" />
    {:else if url === BOOKMARKS_URL}
      <Library mode="bookmarks" />
    {:else if url === SETTINGS_URL}
      <Settings />
    {:else if url === KALI_URL}
      <Kali />
    {:else}
      <NewTab />
    {/if}
  {:else}
    <!-- Palet/öneriler açıkken sayfaların donmuş görüntüsü (bölünmüş görünümde her bölme ayrı) -->
    {#each freeze.shots as s, i (i)}
      {#if s.data}
        {@const d = window.devicePixelRatio || 1}
        <img class="k-snapshot" src={s.data} alt=""
          style:left="{s.left / d}px" style:top="{s.top / d}px"
          style:width="{(s.right - s.left) / d}px" style:height="{(s.bottom - s.top) / d}px" />
      {/if}
    {/each}
  {/if}
</div>

<style>
  .content {
    flex: 1;
    min-width: 0;
    min-height: 0;
    position: relative;
    border-radius: var(--k-content-radius);
    background: var(--k-content-bg);
    box-shadow: var(--k-content-shadow);
    overflow: hidden;
  }
  .k-snapshot {
    position: absolute;
    object-fit: fill;
    user-select: none;
    pointer-events: none;
  }
</style>
