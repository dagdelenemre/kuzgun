<script lang="ts">
  // Ayarlar → Modüller (JS eklenti API'si).
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { t } from "../lib/i18n.svelte";
  import { plugins, enablePlugin } from "../lib/plugins.svelte";
  import type { PluginInfo } from "../lib/types";

  let list = $state<PluginInfo[]>([]);
  let restart = $state(false);

  const load = async () => (list = await ipc.pluginsList());
  onMount(load);

  async function toggle(p: PluginInfo, on: boolean) {
    if (on) await enablePlugin(p.name);
    else {
      await ipc.pluginSetEnabled(p.name, false);
      restart = true;
    }
    load();
  }
</script>

<h3>{t("settings.s.plugins")}</h3>
<p class="warn"><Icon name="shield" size={14} /> {t("plugins.warning")}</p>
<div class="bar">
  <button class="btn" onclick={() => ipc.pluginsOpenDir().then(load)}><Icon name="folder" size={13} /> {t("plugins.folder")}</button>
  <span class="muted">docs/MODULLER.md</span>
</div>
{#if restart}<p class="muted">{t("plugins.restart")}</p>{/if}

{#each list as p (p.name)}
  <div class="item">
    <div class="info">
      <b>{p.name}</b>
      <small>{p.description}</small>
      {#if plugins.errors[p.name]}<small class="err">{plugins.errors[p.name]}</small>{/if}
    </div>
    {#if plugins.loaded.includes(p.name)}<span class="ok">{t("plugins.running")}</span>{/if}
    <input type="checkbox" class="switch" checked={p.enabled} onchange={(e) => toggle(p, (e.target as HTMLInputElement).checked)} />
  </div>
{:else}
  <p class="muted">{t("plugins.none")}</p>
{/each}

<style>
  .warn {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, #ffb35c 14%, transparent);
    color: var(--k-text);
    font-size: 0.9em;
    line-height: 1.5;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0;
  }
  .btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px;
    border: 1px solid var(--k-border);
    border-radius: 7px;
    background: var(--k-input);
    color: var(--k-text);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 0;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .info {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .info small {
    color: var(--k-text-dim);
  }
  .muted {
    color: var(--k-text-dim);
  }
  .err {
    color: #ff8a8a !important;
  }
  .ok {
    color: #5ad1a0;
    font-size: 0.85em;
  }
  .switch {
    width: 38px;
    height: 22px;
    accent-color: var(--k-accent);
  }
</style>
