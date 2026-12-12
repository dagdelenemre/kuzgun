<script lang="ts">
  // Çerez / localStorage / sessionStorage editörü. CDP ile çalışır: HttpOnly çerezler de görünür ve düzenlenir.
  import Icon from "../Icon.svelte";
  import { tools, JWT_RE } from "../../lib/tools.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc } from "../../lib/ipc";
  import { t } from "../../lib/i18n.svelte";
  import { isLinux } from "../../lib/platform";
  import { isInternal } from "../../lib/url";

  interface Cookie {
    name: string;
    value: string;
    domain: string;
    path: string;
    expires: number;
    httpOnly: boolean;
    secure: boolean;
    session: boolean;
    sameSite?: string;
  }
  type Kind = "cookies" | "local" | "session";

  let kind = $state<Kind>("cookies");
  let cookies = $state<Cookie[]>([]);
  let items = $state<[string, string][]>([]);
  let error = $state("");
  let msg = $state("");
  let q = $state("");
  let newName = $state("");
  let newValue = $state("");

  const tab = $derived(app.activeTab);
  const url = $derived(tab && !isInternal(tab.url) ? tab.url : "");
  const origin = $derived.by(() => {
    try {
      return url ? new URL(url).origin : "";
    } catch {
      return "";
    }
  });

  const storageId = (local: boolean) => ({ securityOrigin: origin, isLocalStorage: local });

  async function load() {
    error = "";
    if (!tab || !url) return;
    try {
      if (kind === "cookies") {
        const r = await ipc.cdpCall<{ cookies: Cookie[] }>(tab.id, "Network.getCookies", { urls: [url] });
        cookies = r.cookies.sort((a, b) => a.name.localeCompare(b.name));
      } else {
        await ipc.cdpCall(tab.id, "DOMStorage.enable");
        const r = await ipc.cdpCall<{ entries: [string, string][] }>(tab.id, "DOMStorage.getDOMStorageItems", {
          storageId: storageId(kind === "local"),
        });
        items = r.entries.sort((a, b) => a[0].localeCompare(b[0]));
      }
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    void kind;
    void url;
    void tab?.loading;
    load();
  });

  function flash(m: string) {
    msg = m;
    setTimeout(() => (msg = ""), 1800);
  }

  async function saveCookie(c: Cookie, value: string) {
    if (!tab) return;
    const params: Record<string, unknown> = {
      name: c.name,
      value,
      domain: c.domain,
      path: c.path,
      secure: c.secure,
      httpOnly: c.httpOnly,
    };
    if (c.sameSite) params.sameSite = c.sameSite;
    if (!c.session && c.expires > 0) params.expires = c.expires;
    await ipc.cdpCall(tab.id, "Network.setCookie", params);
    flash(t("tools.saved"));
    load();
  }

  async function deleteCookie(c: Cookie) {
    if (!tab) return;
    await ipc.cdpCall(tab.id, "Network.deleteCookies", { name: c.name, domain: c.domain, path: c.path });
    load();
  }

  async function saveItem(key: string, value: string) {
    if (!tab) return;
    await ipc.cdpCall(tab.id, "DOMStorage.setDOMStorageItem", { storageId: storageId(kind === "local"), key, value });
    flash(t("tools.saved"));
    load();
  }

  async function deleteItem(key: string) {
    if (!tab) return;
    await ipc.cdpCall(tab.id, "DOMStorage.removeDOMStorageItem", { storageId: storageId(kind === "local"), key });
    load();
  }

  async function add() {
    if (!tab || !newName.trim()) return;
    try {
      if (kind === "cookies") await ipc.cdpCall(tab.id, "Network.setCookie", { name: newName.trim(), value: newValue, url });
      else await saveItem(newName.trim(), newValue);
      newName = newValue = "";
      load();
    } catch (e) {
      error = String(e);
    }
  }

  async function exportAll() {
    if (!tab || !url) return;
    const c = await ipc.cdpCall<{ cookies: Cookie[] }>(tab.id, "Network.getCookies", { urls: [url] });
    await ipc.cdpCall(tab.id, "DOMStorage.enable");
    const l = await ipc.cdpCall<{ entries: [string, string][] }>(tab.id, "DOMStorage.getDOMStorageItems", { storageId: storageId(true) });
    const s = await ipc.cdpCall<{ entries: [string, string][] }>(tab.id, "DOMStorage.getDOMStorageItems", { storageId: storageId(false) });
    const data = {
      origin,
      cookies: c.cookies,
      localStorage: Object.fromEntries(l.entries),
      sessionStorage: Object.fromEntries(s.entries),
    };
    await navigator.clipboard.writeText(JSON.stringify(data, null, 2));
    flash(t("tools.copied"));
  }

  async function importAll() {
    if (!tab || !url) return;
    try {
      const data = JSON.parse(await navigator.clipboard.readText());
      for (const c of (data.cookies ?? []) as Cookie[]) {
        const p: Record<string, unknown> = { name: c.name, value: c.value, domain: c.domain, path: c.path ?? "/", secure: !!c.secure, httpOnly: !!c.httpOnly };
        if (c.sameSite) p.sameSite = c.sameSite;
        if (c.expires > 0) p.expires = c.expires;
        await ipc.cdpCall(tab.id, "Network.setCookie", p);
      }
      await ipc.cdpCall(tab.id, "DOMStorage.enable");
      for (const [local, obj] of [[true, data.localStorage], [false, data.sessionStorage]] as const) {
        for (const [key, value] of Object.entries((obj ?? {}) as Record<string, string>)) {
          await ipc.cdpCall(tab.id, "DOMStorage.setDOMStorageItem", { storageId: storageId(local), key, value: String(value) });
        }
      }
      flash(t("tools.imported"));
      load();
    } catch (e) {
      error = `${t("tools.import_failed")}: ${e}`;
    }
  }

  const match = (s: string) => !q.trim() || s.toLowerCase().includes(q.trim().toLowerCase());
  const fmtExp = (c: Cookie) => (c.session || c.expires <= 0 ? t("tools.st.session") : new Date(c.expires * 1000).toLocaleString());
</script>

{#if isLinux}
  <p class="linux-note">{t("linux.no_cdp")}</p>
{:else}
<div class="bar">
  <button class="chip" class:on={kind === "cookies"} onclick={() => (kind = "cookies")}>{t("tools.st.cookies")}</button>
  <button class="chip" class:on={kind === "local"} onclick={() => (kind = "local")}>localStorage</button>
  <button class="chip" class:on={kind === "session"} onclick={() => (kind = "session")}>sessionStorage</button>
  <span class="fill"></span>
  <button class="btn" title={t("tools.st.export")} onclick={exportAll}><Icon name="copy" size={12} /></button>
  <button class="btn" title={t("tools.st.import")} onclick={importAll}><Icon name="download" size={12} /></button>
  <button class="btn" title={t("tools.refresh")} onclick={load}><Icon name="refresh" size={12} /></button>
</div>
<div class="bar">
  <input class="field" style="flex:1" placeholder={t("tools.st.filter")} bind:value={q} spellcheck="false" />
  {#if msg}<span class="muted">{msg}</span>{/if}
</div>

<div class="scroll">
  {#if !url}
    <div class="empty">{t("tools.no_page")}</div>
  {:else}
    <div class="muted origin mono">{origin}</div>
    {#if error}<pre class="err">{error}</pre>{/if}

    {#if kind === "cookies"}
      {#each cookies.filter((c) => match(c.name) || match(c.value)) as c (c.name + c.domain + c.path)}
        <div class="item">
          <div class="head">
            <b class="mono">{c.name}</b>
            <span class="flags muted">
              {c.domain}{c.path} · {fmtExp(c)}
              {#if c.httpOnly}<span class="flag">HttpOnly</span>{/if}
              {#if c.secure}<span class="flag">Secure</span>{/if}
              {#if c.sameSite}<span class="flag">SameSite={c.sameSite}</span>{/if}
            </span>
            <span class="fill"></span>
            {#if JWT_RE.test(c.value)}<button class="chip" onclick={() => tools.sendToDecoder(c.value)}>JWT</button>{/if}
            <button class="icon-btn mini" title={t("library.delete")} onclick={() => deleteCookie(c)}><Icon name="trash" size={12} /></button>
          </div>
          <input class="field mono val" value={c.value} spellcheck="false"
            onkeydown={(e) => e.key === "Enter" && saveCookie(c, (e.target as HTMLInputElement).value)}
            onchange={(e) => saveCookie(c, (e.target as HTMLInputElement).value)} />
        </div>
      {:else}
        <div class="empty">{t("library.empty")}</div>
      {/each}
    {:else}
      {#each items.filter(([k, v]) => match(k) || match(v)) as [k, v] (k)}
        <div class="item">
          <div class="head">
            <b class="mono">{k}</b>
            <span class="muted">{v.length} {t("tools.st.chars")}</span>
            <span class="fill"></span>
            {#if JWT_RE.test(v)}<button class="chip" onclick={() => tools.sendToDecoder(v)}>JWT</button>{/if}
            <button class="chip" onclick={() => tools.sendToDecoder(v)}>{t("tools.to_decoder")}</button>
            <button class="icon-btn mini" title={t("library.delete")} onclick={() => deleteItem(k)}><Icon name="trash" size={12} /></button>
          </div>
          <textarea class="field mono val" rows={v.length > 120 ? 4 : 1} spellcheck="false" value={v}
            onchange={(e) => saveItem(k, (e.target as HTMLTextAreaElement).value)}></textarea>
        </div>
      {:else}
        <div class="empty">{t("library.empty")}</div>
      {/each}
    {/if}

    <h4>{t("tools.st.add")}</h4>
    <div class="bar">
      <input class="field" style="width:30%" placeholder={t("tools.st.name")} bind:value={newName} spellcheck="false" />
      <input class="field" style="flex:1" placeholder={t("tools.st.value")} bind:value={newValue} spellcheck="false" />
      <button class="btn" onclick={add}><Icon name="plus" size={12} /></button>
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
  .fill {
    flex: 1;
  }
  .origin {
    padding: 8px 12px 2px;
  }
  .item {
    padding: 6px 12px;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 4px;
    flex-wrap: wrap;
  }
  .flags {
    font-size: 0.82em;
  }
  .flag {
    margin-left: 4px;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--k-hover);
  }
  .val {
    width: 100%;
  }
</style>
