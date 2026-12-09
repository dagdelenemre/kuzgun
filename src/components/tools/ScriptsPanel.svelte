<script lang="ts">
  // Kullanıcı betikleri ve stilleri (<config>/scripts/*.user.js, *.user.css).
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc, events } from "../../lib/ipc";
  import { t } from "../../lib/i18n.svelte";
  import { isInternal } from "../../lib/url";
  import { matchesAny } from "../../lib/match";
  import type { UserScript } from "../../lib/types";

  let list = $state<UserScript[]>([]);
  let error = $state("");

  onMount(() => {
    ipc.scriptsList().then((l) => (list = l));
    const un = events.on<UserScript[]>("scripts-changed", (l) => (list = l));
    return () => {
      un.then((f) => f());
    };
  });

  const url = $derived(app.activeTab && !isInternal(app.activeTab.url) ? app.activeTab.url : "");
  const here = (s: UserScript) => !!url && matchesAny(url, s.matches) && !matchesAny(url, s.excludes);

  async function create(kind: "js" | "css") {
    error = "";
    try {
      await ipc.scriptCreate(url, kind);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="bar">
  <button class="btn" onclick={() => create("js")}><Icon name="plus" size={12} /> {t("scripts.new_js")}</button>
  <button class="btn" onclick={() => create("css")}><Icon name="plus" size={12} /> {t("scripts.new_css")}</button>
  <span class="fill"></span>
  <button class="btn" title={t("scripts.folder")} onclick={() => ipc.scriptOpen()}><Icon name="folder" size={12} /></button>
  {#if app.activeTab}
    <button class="btn" title={t("scripts.reload")} onclick={() => ipc.tabReload(app.activeTab!.id)}><Icon name="refresh" size={12} /></button>
  {/if}
</div>
<p class="muted note">{t("scripts.note")}</p>
{#if error}<pre class="err">{error}</pre>{/if}

<div class="scroll">
  {#each list as s (s.file)}
    <div class="item" class:off={!s.enabled}>
      <span class="kind" class:css={s.kind === "css"}>{s.kind.toUpperCase()}</span>
      <div class="info">
        <b>{s.name}</b>
        <small class="mono">{s.matches.join(", ")}{s.excludes.length ? ` − ${s.excludes.join(", ")}` : ""} · {s.runAt}</small>
      </div>
      {#if here(s)}<span class="here" title={t("scripts.here")}>●</span>{/if}
      <button class="icon-btn mini" title={t("scripts.edit")} onclick={() => ipc.scriptOpen(s.file)}><Icon name="code" size={12} /></button>
      <input type="checkbox" checked={s.enabled} title={t("ext.enabled")} onchange={(e) => ipc.scriptSetEnabled(s.file, (e.target as HTMLInputElement).checked)} />
    </div>
  {:else}
    <div class="empty">{t("scripts.none")}</div>
  {/each}
</div>

<style>
  .fill {
    flex: 1;
  }
  .note {
    margin: 6px 12px;
    font-size: 0.85em;
    line-height: 1.45;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .item.off {
    opacity: 0.5;
  }
  .kind {
    flex: none;
    width: 32px;
    padding: 2px 0;
    border-radius: 4px;
    text-align: center;
    font-size: 0.72em;
    font-weight: 700;
    background: color-mix(in srgb, #ffb35c 25%, transparent);
    color: #ffb35c;
  }
  .kind.css {
    background: color-mix(in srgb, #5cc8ff 25%, transparent);
    color: #5cc8ff;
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
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .here {
    color: #5ad1a0;
    font-size: 0.8em;
  }
</style>
