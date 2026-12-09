<script lang="ts">
  // Tekrarla: isteği düzenleyip yeniden gönder. İstek aktif alanın ağ yolundan (Tor, Burp, Anti-DPI…) geçer.
  import Icon from "../Icon.svelte";
  import { tools, toCurl } from "../../lib/tools.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc } from "../../lib/ipc";
  import { t } from "../../lib/i18n.svelte";
  import type { RepeatResponse } from "../../lib/types";

  const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

  let method = $state("GET");
  let url = $state("");
  let headersText = $state("");
  let bodyText = $state("");
  let insecure = $state(false);
  let sending = $state(false);
  let resp = $state<RepeatResponse | null>(null);
  let error = $state("");
  let history = $state<{ method: string; url: string; status: number | string; ms: number }[]>([]);

  // Ağ panelinden "Tekrarla'ya gönder" gelince formu doldur.
  $effect(() => {
    void tools.repeaterSeq;
    const r = tools.repeater;
    method = r.method;
    url = r.url;
    headersText = r.headers.map(([k, v]) => `${k}: ${v}`).join("\n");
    bodyText = r.body ?? "";
    insecure = r.insecure;
  });

  function parseHeaders(): [string, string][] {
    return headersText
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .map((l) => {
        const i = l.indexOf(":", l.startsWith(":") ? 1 : 0);
        return (i > 0 ? [l.slice(0, i).trim(), l.slice(i + 1).trim()] : [l, ""]) as [string, string];
      });
  }

  async function send() {
    if (!url.trim()) return;
    sending = true;
    error = "";
    resp = null;
    try {
      resp = await ipc.repeaterSend({ method, url: url.trim(), headers: parseHeaders(), body: bodyText || null, insecure });
      history = [{ method, url, status: resp.status, ms: resp.elapsedMs }, ...history].slice(0, 20);
    } catch (e) {
      error = String(e);
      history = [{ method, url, status: "✕", ms: 0 }, ...history].slice(0, 20);
    } finally {
      sending = false;
    }
  }

  function pretty(r: RepeatResponse) {
    const ct = r.headers.find(([k]) => k.toLowerCase() === "content-type")?.[1] ?? "";
    if (ct.includes("json")) {
      try {
        return JSON.stringify(JSON.parse(r.body), null, 2);
      } catch {
        /* JSON değil */
      }
    }
    return r.body;
  }

  const mode = $derived(t(`net.mode.${app.netMode}`));
</script>

<div class="bar">
  <select class="field" bind:value={method}>
    {#each METHODS as m (m)}<option>{m}</option>{/each}
  </select>
  <input class="field" style="flex:1" bind:value={url} placeholder="https://hedef/yol?x=1" spellcheck="false"
    onkeydown={(e) => e.key === "Enter" && e.ctrlKey && send()} />
  <button class="btn primary" disabled={sending} onclick={send} title="Ctrl+Enter">
    {sending ? "…" : t("tools.rep.send")}
  </button>
</div>
<div class="bar muted small">
  <Icon name="globe" size={12} /> {t("tools.rep.via", { mode })}
  <label class="chk"><input type="checkbox" bind:checked={insecure} /> {t("tools.rep.insecure")}</label>
  <button class="chip" onclick={() => navigator.clipboard.writeText(toCurl({ method, url, reqHeaders: Object.fromEntries(parseHeaders()), postData: bodyText }))}>cURL</button>
</div>

<div class="scroll">
  <h4>{t("tools.net.req_headers")}</h4>
  <textarea class="field area" rows="6" bind:value={headersText} spellcheck="false" placeholder="Authorization: Bearer …"></textarea>
  <h4>{t("tools.net.payload")}</h4>
  <textarea class="field area" rows="4" bind:value={bodyText} spellcheck="false"></textarea>

  {#if error}<pre class="err">{error}</pre>{/if}
  {#if resp}
    <h4>{t("tools.rep.response")}</h4>
    <div class="kv">
      <span>{t("tools.net.status")}</span><span class:ok={resp.status < 400} class:bad={resp.status >= 400}>{resp.status} {resp.statusText}</span>
      <span>{t("tools.net.time")}</span><span>{resp.elapsedMs} ms · {resp.version}</span>
      <span>{t("tools.rep.size")}</span><span>{resp.size} B{resp.bodyTruncated ? " (kırpıldı)" : ""}</span>
    </div>
    <h4>{t("tools.net.res_headers")}</h4>
    <div class="kv">
      {#each resp.headers as [k, v], i (i)}<span>{k}</span><span>{v}</span>{/each}
    </div>
    <h4>{t("tools.net.body")}</h4>
    <div class="bar">
      <button class="btn" onclick={() => navigator.clipboard.writeText(resp!.body)}>{t("tools.copy")}</button>
      <button class="btn" onclick={() => tools.sendToDecoder(resp!.body)}>{t("tools.to_decoder")}</button>
    </div>
    <pre>{pretty(resp)}</pre>
  {/if}

  {#if history.length}
    <h4>{t("tools.rep.history")}</h4>
    {#each history as h, i (i)}
      <div class="hist mono"><span class="muted">{h.status}</span> {h.method} {h.url} <span class="muted">{h.ms ? `${h.ms} ms` : ""}</span></div>
    {/each}
  {/if}
</div>

<style>
  .small {
    font-size: 0.85em;
    gap: 8px;
  }
  .chk {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
  }
  .area {
    display: block;
    width: calc(100% - 24px);
    margin: 0 12px;
  }
  .ok {
    color: #5ad1a0;
  }
  .bad {
    color: #ff7b7b;
  }
  .hist {
    padding: 2px 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
