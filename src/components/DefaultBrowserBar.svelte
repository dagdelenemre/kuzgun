<script lang="ts">
  // Açılışta "Kuzgun varsayılan tarayıcın olsun mu?" şeridi. Sayfanın üstünde, kabukta çizilir.
  import { defaultBrowser as db } from "../lib/defaultbrowser.svelte";
  import { t } from "../lib/i18n.svelte";
  import logo from "../assets/logo.svg";
</script>

<div class="dbbar" role="status">
  <img src={logo} alt="" width="22" height="22" />
  {#if db.waiting}
    <span class="msg">{t("db.waiting")}</span>
    <span class="fill"></span>
    <button class="ghost" onclick={() => db.later()}>{t("db.close")}</button>
  {:else}
    <span class="msg">{t("db.ask")}</span>
    <span class="fill"></span>
    <button class="primary" onclick={() => db.make()}>{t("db.make")}</button>
    <button class="ghost" onclick={() => db.later()}>{t("db.later")}</button>
    <button class="link" onclick={() => db.never()}>{t("db.never")}</button>
  {/if}
</div>

<style>
  .dbbar {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    min-height: 42px;
    margin-bottom: var(--k-content-margin);
    padding: 6px 8px 6px 12px;
    border-radius: var(--k-content-radius);
    background: var(--k-content-bg);
    box-shadow: var(--k-content-shadow);
    font-size: 0.92em;
  }
  img {
    border-radius: 6px;
    flex: none;
  }
  .msg {
    color: var(--k-text);
  }
  .fill {
    flex: 1;
  }
  button {
    height: 28px;
    padding: 0 12px;
    border-radius: 7px;
    font: inherit;
    white-space: nowrap;
  }
  .primary {
    border: 0;
    background: var(--k-accent);
    color: #fff;
    font-weight: 600;
  }
  .ghost {
    border: 1px solid var(--k-border);
    background: transparent;
    color: var(--k-text);
  }
  .link {
    border: 0;
    background: transparent;
    color: var(--k-text-dim);
  }
  .ghost:hover,
  .link:hover {
    background: var(--k-hover);
  }
</style>
