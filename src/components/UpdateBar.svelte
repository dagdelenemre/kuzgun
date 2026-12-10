<script lang="ts">
  // "Yeni sürüm hazır" şeridi: tek tıkla indirir, imzasını doğrular, kurar ve Kuzgun'u yeniden açar.
  import { updates } from "../lib/update.svelte";
  import { t } from "../lib/i18n.svelte";
  import logo from "../assets/logo.svg";
</script>

<div class="upbar" role="status">
  <img src={logo} alt="" width="22" height="22" />
  {#if updates.state === "installing"}
    <span class="msg">{t("update.installing", { p: Math.round(updates.progress * 100) })}</span>
    <span class="track"><span class="fill-bar" style:width="{Math.round(updates.progress * 100)}%"></span></span>
  {:else}
    <span class="msg">{t("update.ready", { v: updates.version })}</span>
    <span class="grow"></span>
    <button class="primary" onclick={() => updates.install()}>{t("update.install")}</button>
    <button class="ghost" onclick={() => (updates.bar = false)}>{t("update.later")}</button>
  {/if}
</div>

<style>
  .upbar {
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
  .grow {
    flex: 1;
  }
  .track {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--k-input);
    overflow: hidden;
  }
  .fill-bar {
    display: block;
    height: 100%;
    background: var(--k-accent);
    transition: width 0.2s;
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
  .ghost:hover {
    background: var(--k-hover);
  }
</style>
