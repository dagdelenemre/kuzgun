<script lang="ts">
  // Ayarlar → Eklentiler: paketlenmemiş Chrome eklentileri.
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { app } from "../lib/store.svelte";
  import { t } from "../lib/i18n.svelte";
  import { isLinux } from "../lib/platform";
  import type { ExtInfo } from "../lib/types";

  let list = $state<ExtInfo[]>([]);
  let path = $state("");
  let error = $state("");
  let busy = $state(false);

  async function load() {
    error = "";
    try {
      list = await ipc.extensionsList();
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    void app.activeWorkspace;
    void app.config?.extensions.paths.length;
    load();
  });

  async function add() {
    if (!path.trim()) return;
    busy = true;
    error = "";
    try {
      await ipc.extensionAdd(path.trim());
      path = "";
      setTimeout(load, 800);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function open(e: ExtInfo) {
    if (e.id && e.page) await ipc.tabCreate(`chrome-extension://${e.id}/${e.page}`, { activate: true });
  }
</script>

{#if isLinux}
  <p class="linux-note">{t("linux.no_extensions")}</p>
{:else}
<h3>{t("settings.s.extensions")}</h3>
<p class="note">{t("ext.note")}</p>

<div class="add">
  <input class="txt" placeholder="C:\eklentiler\ublock-origin" bind:value={path} spellcheck="false" onkeydown={(e) => e.key === "Enter" && add()} />
  <button class="btn" disabled={busy} onclick={add}><Icon name="plus" size={13} /> {t("ext.add")}</button>
</div>
{#if error}<p class="err">{error}</p>{/if}

{#each list as e (e.id || e.path)}
  <div class="ext">
    <div class="info">
      <b>{e.name}</b>
      <small>{e.id || t("ext.pending")}{e.path ? ` · ${e.path}` : ""}</small>
    </div>
    {#if e.id}
      {#if e.page}<button class="mini" onclick={() => open(e)}>{t("ext.open")}</button>{/if}
      <input type="checkbox" class="switch" checked={e.enabled} title={t("ext.enabled")}
        onchange={async (ev) => { await ipc.extensionSetEnabled(e.id, (ev.target as HTMLInputElement).checked); load(); }} />
    {/if}
    <button class="mini" title={t("library.delete")} onclick={async () => { await ipc.extensionRemove({ id: e.id || undefined, path: e.path ?? undefined }); setTimeout(load, 500); }}>
      <Icon name="trash" size={12} />
    </button>
  </div>
{:else}
  <p class="empty">{t("ext.none")}</p>
{/each}
{/if}

<style>
  .linux-note {
    padding: 14px;
    opacity: 0.75;
    line-height: 1.5;
  }
  .note {
    color: var(--k-text-dim);
    font-size: 0.9em;
    margin: -6px 0 14px;
    line-height: 1.5;
  }
  .add {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }
  .txt {
    flex: 1;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--k-border);
    border-radius: 7px;
    background: var(--k-input);
    color: var(--k-text);
    font: inherit;
  }
  .btn,
  .mini {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--k-border);
    border-radius: 7px;
    background: var(--k-input);
    color: var(--k-text);
  }
  .mini {
    height: 26px;
    padding: 0 9px;
    font-size: 0.85em;
  }
  .ext {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 0;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .info small {
    color: var(--k-text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .switch {
    width: 38px;
    height: 22px;
    accent-color: var(--k-accent);
  }
  .err {
    color: #ff8a8a;
  }
  .empty {
    color: var(--k-text-dim);
  }
</style>
