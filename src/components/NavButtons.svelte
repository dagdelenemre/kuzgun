<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/store.svelte";
  import { runAction } from "../lib/actions";
  import { t } from "../lib/i18n.svelte";

  const tab = $derived(app.activeTab);
</script>

<div class="nav">
  <button class="icon-btn" title={t("nav.back")} disabled={!tab?.canBack} onclick={() => runAction("nav.back")}>
    <Icon name="arrow-left" />
  </button>
  <button class="icon-btn" title={t("nav.forward")} disabled={!tab?.canForward} onclick={() => runAction("nav.forward")}>
    <Icon name="arrow-right" />
  </button>
  {#if tab?.loading}
    <button class="icon-btn" title={t("nav.stop")} onclick={() => runAction("nav.stop")}><Icon name="x" /></button>
  {:else}
    <button class="icon-btn" title={t("tab.reload")} disabled={!tab} onclick={() => runAction("tab.reload")}>
      <Icon name="refresh" />
    </button>
  {/if}
</div>

<style>
  .nav {
    display: flex;
    gap: 2px;
    flex: none;
  }
</style>
