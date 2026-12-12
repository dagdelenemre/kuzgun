<script lang="ts">
  // Alan proxy'si (Burp/ZAP) + istek başlığı kuralları.
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc } from "../../lib/ipc";
  import { t } from "../../lib/i18n.svelte";
  import { isLinux } from "../../lib/platform";
  import type { HeaderRule } from "../../lib/types";

  let rules = $state<HeaderRule[]>([]);
  let saved = $state(false);
  let proxyUrl = $state("");
  let trust = $state(false);

  onMount(async () => {
    rules = await ipc.headerRulesGet();
  });

  // Alan değişince proxy alanlarını o alanın değerleriyle doldur.
  $effect(() => {
    proxyUrl = app.workspace?.proxyUrl ?? "";
    trust = app.workspace?.trustProxyCert ?? false;
  });

  let timer = 0;
  function persist() {
    clearTimeout(timer);
    timer = window.setTimeout(async () => {
      await ipc.headerRulesSet($state.snapshot(rules) as HeaderRule[]);
      saved = true;
      setTimeout(() => (saved = false), 1200);
    }, 300);
  }

  function addRule() {
    rules = [...rules, { enabled: true, host: "*", action: "set", name: "", value: "" }];
  }

  function saveProxy() {
    ipc.workspaceSetProxy(app.activeWorkspace, proxyUrl.trim(), trust);
  }

  const fallback = $derived(app.config?.network.upstream_proxy ?? "");
  const inProxyMode = $derived(app.netMode === "proxy");
</script>

<div class="scroll">
  <h4>{t("tools.rules.proxy_title", { ws: app.workspace?.name ?? "" })}</h4>
  <div class="bar col" style="flex-direction:column;align-items:stretch">
    <input class="field" placeholder={fallback} bind:value={proxyUrl} onchange={saveProxy} spellcheck="false" />
    <label class="chk"><input type="checkbox" bind:checked={trust} onchange={saveProxy} /> {t("tools.rules.trust")}</label>
    <p class="muted note">{t("tools.rules.proxy_note")}</p>
    {#if !inProxyMode}
      <button class="btn" onclick={() => ipc.workspaceSetNetwork(app.activeWorkspace, "proxy")}>{t("tools.rules.enable_proxy")}</button>
    {/if}
  </div>

  <h4>{t("tools.rules.headers")} {#if saved}<span class="muted">✓</span>{/if}</h4>
  <p class="muted note">{t("tools.rules.headers_note")}</p>
  {#if isLinux}<p class="muted note">{t("tools.rules.linux_note")}</p>{/if}
  {#each rules as r, i (i)}
    <div class="rule">
      <input type="checkbox" bind:checked={r.enabled} onchange={persist} title={t("tools.rules.enabled")} />
      <input class="field host" bind:value={r.host} oninput={persist} placeholder="example.com / *" spellcheck="false" />
      <select class="field" bind:value={r.action} onchange={persist}>
        <option value="set">{t("tools.rules.set")}</option>
        <option value="remove">{t("tools.rules.remove")}</option>
      </select>
      <input class="field name" bind:value={r.name} oninput={persist} placeholder="X-Forwarded-For" spellcheck="false" />
      {#if r.action === "set"}
        <input class="field value" bind:value={r.value} oninput={persist} placeholder="127.0.0.1" spellcheck="false" />
      {/if}
      <button class="icon-btn mini" onclick={() => { rules = rules.filter((_, j) => j !== i); persist(); }}><Icon name="trash" size={12} /></button>
    </div>
  {/each}
  <div class="bar"><button class="btn" onclick={addRule}><Icon name="plus" size={12} /> {t("tools.rules.add")}</button></div>
</div>

<style>
  .bar.col {
    flex-direction: column;
    align-items: stretch;
    border-bottom: 0;
  }
  .chk {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .note {
    margin: 0 12px 6px;
    font-size: 0.85em;
  }
  .bar.col .note {
    margin: 0;
  }
  .rule {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 12px;
    flex-wrap: wrap;
  }
  .host {
    width: 120px;
  }
  .name {
    width: 130px;
  }
  .value {
    flex: 1;
    min-width: 80px;
  }
</style>
