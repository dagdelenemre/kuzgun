<script lang="ts">
  import Icon from "../Icon.svelte";
  import { tools, toCurl, type NetEntry } from "../../lib/tools.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc } from "../../lib/ipc";
  import { t } from "../../lib/i18n.svelte";
  import { isLinux } from "../../lib/platform";

  const TYPES = ["all", "Document", "XHR", "Fetch", "Script", "Stylesheet", "Image", "Font", "Media", "WebSocket", "Other"] as const;

  let q = $state("");
  let type = $state<(typeof TYPES)[number]>("all");
  let selKey = $state<string | null>(null);
  let body = $state<{ key: string; text: string; base64: boolean } | null>(null);
  let bodyErr = $state("");
  let copied = $state("");

  const tabId = $derived(app.activeTab?.id ?? -1);
  const all = $derived(tools.net[tabId] ?? []);
  const rows = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    const neg = needle.startsWith("-") ? needle.slice(1) : "";
    return all
      .filter((e) => {
        // "Other": listede ayrı düğmesi olmayan her tür.
        const known = TYPES.includes(e.type as never) && e.type !== "Other";
        if (type !== "all" && (type === "Other" ? known : e.type !== type)) return false;
        if (!needle || needle === "-") return true;
        const hay = `${e.method} ${e.url} ${e.status ?? ""}`.toLowerCase();
        return neg ? !hay.includes(neg) : hay.includes(needle);
      })
      .slice(-600);
  });
  const sel = $derived(all.find((e) => e.key === selKey) ?? null);

  function pathOf(url: string) {
    try {
      const u = new URL(url);
      return { host: u.host, path: u.pathname + u.search };
    } catch {
      return { host: "", path: url };
    }
  }
  const fmtSize = (n?: number) => (n == null ? "" : n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);
  const fmtTime = (e: NetEntry) => (e.end ? `${Math.round((e.end - e.start) * 1000)} ms` : "");
  const statusClass = (e: NetEntry) => (e.failed ? "bad" : !e.status ? "" : e.status >= 400 ? "bad" : e.status >= 300 ? "warn" : "ok");

  async function loadBody(e: NetEntry) {
    bodyErr = "";
    try {
      const r = await ipc.cdpCall<{ body: string; base64Encoded: boolean }>(tabId, "Network.getResponseBody", { requestId: e.requestId });
      body = { key: e.key, text: r.base64Encoded ? r.body : r.body, base64: r.base64Encoded };
    } catch (err) {
      bodyErr = String(err);
    }
  }

  async function copy(text: string, what: string) {
    await navigator.clipboard.writeText(text);
    copied = what;
    setTimeout(() => (copied = ""), 1500);
  }

  function pretty(text: string, mime?: string) {
    if (mime?.includes("json") || /^\s*[[{]/.test(text)) {
      try {
        return JSON.stringify(JSON.parse(text), null, 2);
      } catch {
        /* JSON değil */
      }
    }
    return text;
  }
</script>

{#if isLinux}
  <p class="linux-note">{t("linux.no_cdp")}</p>
{:else}
<div class="bar">
  <input class="field" style="flex:1" placeholder={t("tools.net.filter")} bind:value={q} spellcheck="false" />
  <button class="btn" title={tools.paused ? t("tools.net.resume") : t("tools.net.pause")} onclick={() => (tools.paused = !tools.paused)}>
    <Icon name={tools.paused ? "play" : "pause"} size={13} />
  </button>
  <button class="btn" title={t("tools.net.clear")} onclick={() => { tools.clear(tabId); selKey = null; }}><Icon name="trash" size={13} /></button>
</div>
<div class="bar types">
  {#each TYPES as ty (ty)}
    <button class="chip" class:on={type === ty} onclick={() => (type = ty)}>{ty === "all" ? t("tools.net.all") : ty}</button>
  {/each}
  <span class="muted count">{rows.length} / {all.length}</span>
</div>

<div class="split" class:has-detail={!!sel}>
  <div class="scroll list">
    {#if !all.length}
      <div class="empty">{t("tools.net.empty")}</div>
    {/if}
    {#each rows as e (e.key)}
      {@const p = pathOf(e.url)}
      <button class="row" class:sel={e.key === selKey} onclick={() => { selKey = e.key; body = null; }}>
        <span class="st {statusClass(e)}">{e.failed ? "✕" : (e.status ?? "…")}</span>
        <span class="m">{e.method}</span>
        <span class="u" title={e.url}><b>{p.path || "/"}</b> <span class="muted">{p.host}</span></span>
        <span class="muted sz">{e.fromCache ? t("tools.net.cache") : fmtSize(e.size)}</span>
      </button>
    {/each}
  </div>

  {#if sel}
    <div class="scroll detail">
      <div class="bar">
        <button class="btn" onclick={() => tools.sendToRepeater(sel)}><Icon name="repeat" size={12} /> {t("tools.net.to_repeater")}</button>
        <button class="btn" onclick={() => copy(toCurl(sel), "curl")}>{copied === "curl" ? "✓" : t("tools.net.copy_curl")}</button>
        <span class="fill"></span>
        <button class="icon-btn mini" onclick={() => (selKey = null)}><Icon name="x" size={12} /></button>
      </div>
      <h4>{t("tools.net.general")}</h4>
      <div class="kv">
        <span>URL</span><span>{sel.url}</span>
        <span>{t("tools.net.status")}</span><span>{sel.failed ?? `${sel.status ?? "…"} ${sel.statusText ?? ""}`}</span>
        <span>{t("tools.net.type")}</span><span>{sel.type} {sel.mimeType ? `· ${sel.mimeType}` : ""}</span>
        {#if sel.remoteIp}<span>{t("tools.net.remote")}</span><span>{sel.remoteIp}</span>{/if}
        {#if sel.protocol}<span>{t("tools.net.protocol")}</span><span>{sel.protocol}</span>{/if}
        {#if sel.end}<span>{t("tools.net.time")}</span><span>{fmtTime(sel)}</span>{/if}
        {#if sel.security}<span>TLS</span><span>{sel.security.protocol} · {sel.security.cipher}</span>{/if}
      </div>
      <h4>{t("tools.net.req_headers")}</h4>
      <div class="kv">
        {#each Object.entries(sel.reqHeaders) as [k, v] (k)}<span>{k}</span><span>{v}</span>{/each}
      </div>
      {#if sel.postData}
        <h4>{t("tools.net.payload")}</h4>
        <pre>{pretty(sel.postData)}</pre>
      {/if}
      {#if sel.resHeaders}
        <h4>{t("tools.net.res_headers")}</h4>
        <div class="kv">
          {#each Object.entries(sel.resHeaders) as [k, v] (k)}<span>{k}</span><span>{v}</span>{/each}
        </div>
      {/if}
      <h4>{t("tools.net.body")}</h4>
      {#if body?.key === sel.key}
        <div class="bar">
          <button class="btn" onclick={() => copy(body!.text, "body")}>{copied === "body" ? "✓" : t("tools.copy")}</button>
          <button class="btn" onclick={() => tools.sendToDecoder(body!.text)}>{t("tools.to_decoder")}</button>
          {#if body.base64}<span class="muted">base64</span>{/if}
        </div>
        <pre>{pretty(body.text.length > 200000 ? body.text.slice(0, 200000) + "\n…" : body.text, sel.mimeType)}</pre>
      {:else}
        <div class="bar"><button class="btn" onclick={() => loadBody(sel)}>{t("tools.net.load_body")}</button></div>
        {#if bodyErr}<pre class="err">{bodyErr}</pre>{/if}
      {/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .linux-note {
    padding: 14px;
    opacity: 0.75;
    line-height: 1.5;
  }
  .types {
    gap: 4px;
    padding-top: 4px;
    padding-bottom: 6px;
  }
  .count {
    margin-left: auto;
    font-size: 0.85em;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .split.has-detail .list {
    flex: 0 0 42%;
    border-bottom: 1px solid var(--k-border);
  }
  .row {
    width: 100%;
    display: grid;
    grid-template-columns: 34px 50px 1fr auto;
    gap: 8px;
    align-items: center;
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 50%, transparent);
    background: transparent;
    color: var(--k-text);
    text-align: left;
    font-size: 0.9em;
  }
  .row:hover {
    background: var(--k-hover);
  }
  .row.sel {
    background: color-mix(in srgb, var(--k-accent) 20%, transparent);
  }
  .st {
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }
  .st.ok {
    color: #5ad1a0;
  }
  .st.warn {
    color: #ffb35c;
  }
  .st.bad {
    color: #ff7b7b;
  }
  .m {
    color: var(--k-text-dim);
    font-size: 0.85em;
  }
  .u {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .u b {
    font-weight: 500;
  }
  .sz {
    font-size: 0.85em;
    font-variant-numeric: tabular-nums;
  }
  .detail {
    flex: 1;
  }
  .fill {
    flex: 1;
  }
</style>
