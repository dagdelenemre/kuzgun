<script lang="ts">
  // Bir modülün paneli: modülün render(el) fonksiyonu bu kutuya çizer.
  import { onMount } from "svelte";
  import type { PluginPanel } from "../../lib/plugins.svelte";

  let { panel }: { panel: PluginPanel } = $props();
  let el: HTMLDivElement;
  let error = $state("");

  onMount(() => {
    let cleanup: void | (() => void);
    try {
      cleanup = panel.render(el);
    } catch (e) {
      error = String(e);
    }
    return () => {
      try {
        if (typeof cleanup === "function") cleanup();
      } catch {
        /* modül temizliği başarısız */
      }
      el.replaceChildren();
    };
  });
</script>

{#if error}<pre class="err">{panel.plugin}: {error}</pre>{/if}
<div class="scroll" bind:this={el}></div>
