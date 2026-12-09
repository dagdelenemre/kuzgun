<script lang="ts">
  // Sertifika görüntüleyici: TLS ayrıntıları + tüm zincir (SHA-256/SHA-1 parmak izi, PEM kopyalama).
  import Icon from "../Icon.svelte";
  import { tools } from "../../lib/tools.svelte";
  import { app } from "../../lib/store.svelte";
  import { ipc } from "../../lib/ipc";
  import { t, language } from "../../lib/i18n.svelte";
  import { isInternal } from "../../lib/url";

  const tab = $derived(app.activeTab);
  const cs = $derived(tab ? tools.cert[tab.id] : undefined);
  // Ağ kaydındaki ana belge yanıtı: SAN listesi orada.
  const doc = $derived.by(() => {
    if (!tab) return undefined;
    const list = tools.net[tab.id] ?? [];
    for (let i = list.length - 1; i >= 0; i--) {
      if (list[i].type === "Document" && list[i].security && list[i].url.split("#")[0] === tab.url.split("#")[0]) return list[i];
    }
  });
  const sec = $derived(doc?.security);
  const subject = $derived(cs?.subjectName ?? sec?.subjectName);
  const issuer = $derived(cs?.issuer ?? sec?.issuer);
  const from = $derived(cs?.validFrom ?? sec?.validFrom);
  const to = $derived(cs?.validTo ?? sec?.validTo);
  const locale = $derived(language() === "tr" ? "tr-TR" : "en-US");
  const daysLeft = $derived(to ? Math.floor((to * 1000 - Date.now()) / 86400000) : null);

  let prints = $state<{ sha256: string; sha1: string }[]>([]);
  let copied = $state(-1);

  const der = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
  const hex = (buf: ArrayBuffer) => Array.from(new Uint8Array(buf), (b) => b.toString(16).padStart(2, "0").toUpperCase()).join(":");

  $effect(() => {
    const chain = cs?.certificate ?? [];
    Promise.all(
      chain.map(async (c) => ({
        sha256: hex(await crypto.subtle.digest("SHA-256", der(c))),
        sha1: hex(await crypto.subtle.digest("SHA-1", der(c))),
      })),
    ).then((p) => (prints = p));
  });

  function pem(b64: string) {
    return `-----BEGIN CERTIFICATE-----\n${b64.match(/.{1,64}/g)!.join("\n")}\n-----END CERTIFICATE-----\n`;
  }

  async function copyPem(i: number) {
    await navigator.clipboard.writeText(pem(cs!.certificate![i]));
    copied = i;
    setTimeout(() => (copied = -1), 1500);
  }

  const fmt = (s?: number) => (s ? new Date(s * 1000).toLocaleString(locale) : "—");
</script>

<div class="bar">
  <span class="muted">{tab && !isInternal(tab.url) ? tab.url : ""}</span>
  <span class="fill"></span>
  <button class="btn" title={t("tools.cert.reload")} onclick={() => tab && ipc.tabReload(tab.id)}><Icon name="refresh" size={12} /> {t("tools.cert.reload")}</button>
</div>

<div class="scroll">
  {#if !tab || isInternal(tab.url)}
    <div class="empty">{t("tools.no_page")}</div>
  {:else if !tab.url.startsWith("https://")}
    <div class="empty err">{t("tools.cert.not_https")}</div>
  {:else if !subject && !cs}
    <div class="empty">{t("tools.cert.waiting")}</div>
  {:else}
    {#if cs?.securityState && cs.securityState !== "secure"}
      <pre class="err">{t("tools.cert.state")}: {cs.securityState}{cs.certificateNetworkError ? ` · ${cs.certificateNetworkError}` : ""}</pre>
    {/if}
    <h4>{t("tools.cert.connection")}</h4>
    <div class="kv">
      <span>{t("tools.net.protocol")}</span><span>{cs?.protocol ?? sec?.protocol ?? "—"}</span>
      <span>{t("tools.cert.kex")}</span><span>{cs?.keyExchange || sec?.keyExchange || cs?.keyExchangeGroup || sec?.keyExchangeGroup || "—"}</span>
      <span>{t("tools.cert.cipher")}</span><span>{cs?.cipher ?? sec?.cipher ?? "—"}</span>
    </div>
    <h4>{t("tools.cert.certificate")}</h4>
    <div class="kv">
      <span>{t("tools.cert.subject")}</span><span>{subject ?? "—"}</span>
      <span>{t("tools.cert.issuer")}</span><span>{issuer ?? "—"}</span>
      <span>{t("tools.cert.from")}</span><span>{fmt(from)}</span>
      <span>{t("tools.cert.to")}</span><span class:err={daysLeft != null && daysLeft < 14}>{fmt(to)}{daysLeft != null ? ` (${t("tools.cert.days", { n: daysLeft })})` : ""}</span>
      {#if sec?.sanList?.length}<span>SAN</span><span>{sec.sanList.join(", ")}</span>{/if}
    </div>
    {#if cs?.certificate?.length}
      <h4>{t("tools.cert.chain")} ({cs.certificate.length})</h4>
      {#each cs.certificate as _c, i (i)}
        <div class="link">
          <div class="head"><b>#{i + 1}</b> {i === 0 ? t("tools.cert.leaf") : i === cs.certificate.length - 1 ? t("tools.cert.root") : t("tools.cert.intermediate")}
            <span class="fill"></span>
            <button class="chip" onclick={() => copyPem(i)}>{copied === i ? "✓" : "PEM"}</button>
          </div>
          {#if prints[i]}
            <div class="kv">
              <span>SHA-256</span><span>{prints[i].sha256}</span>
              <span>SHA-1</span><span>{prints[i].sha1}</span>
            </div>
          {/if}
        </div>
      {/each}
    {:else}
      <p class="muted note">{t("tools.cert.chain_hint")}</p>
    {/if}
  {/if}
</div>

<style>
  .fill {
    flex: 1;
  }
  .link {
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px 0;
  }
  .note {
    padding: 0 12px;
  }
</style>
