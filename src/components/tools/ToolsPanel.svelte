<script lang="ts">
  import Icon from "../Icon.svelte";
  import NetworkPanel from "./NetworkPanel.svelte";
  import RepeaterPanel from "./RepeaterPanel.svelte";
  import StoragePanel from "./StoragePanel.svelte";
  import CertPanel from "./CertPanel.svelte";
  import DecoderPanel from "./DecoderPanel.svelte";
  import RulesPanel from "./RulesPanel.svelte";
  import ScriptsPanel from "./ScriptsPanel.svelte";
  import PluginPanelHost from "./PluginPanelHost.svelte";
  import { plugins } from "../../lib/plugins.svelte";
  import { tools, type Panel } from "../../lib/tools.svelte";
  import { app } from "../../lib/store.svelte";
  import { t } from "../../lib/i18n.svelte";

  const TABS: { id: Panel; icon: string }[] = [
    { id: "network", icon: "activity" },
    { id: "repeater", icon: "repeat" },
    { id: "storage", icon: "database" },
    { id: "cert", icon: "lock" },
    { id: "decoder", icon: "code" },
    { id: "rules", icon: "sliders" },
    { id: "scripts", icon: "script" },
  ];

  // Panel açıkken aktif sekmenin DevTools olaylarına abone ol.
  $effect(() => {
    void tools.open;
    void app.activeTab?.id;
    tools.syncSubscription();
  });

  function startResize(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const startX = e.clientX;
    const startW = tools.width;
    const right = app.config?.layout.tabs === "vertical" && app.config.layout.sidebar_position === "right";
    const move = (ev: PointerEvent) => tools.setWidth(startW + (right ? ev.clientX - startX : startX - ev.clientX));
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  }
</script>

<aside class="tools" style:width="{tools.width}px">
  <div class="grip" role="separator" aria-orientation="vertical" onpointerdown={startResize}></div>
  <header>
    {#each TABS as tab (tab.id)}
      <button class="tab" class:on={tools.panel === tab.id} title={t(`tools.${tab.id}`)} onclick={() => (tools.panel = tab.id)}>
        <Icon name={tab.icon} size={14} />
        <span>{t(`tools.${tab.id}`)}</span>
      </button>
    {/each}
    {#each plugins.panels as p (p.key)}
      <button class="tab" class:on={tools.panel === `plugin:${p.key}`} title={`${p.title} (${p.plugin})`} onclick={() => (tools.panel = `plugin:${p.key}`)}>
        <Icon name={p.icon} size={14} />
        <span>{p.title}</span>
      </button>
    {/each}
    <span class="fill"></span>
    <button class="icon-btn mini" title={t("tools.close")} onclick={() => (tools.open = false)}><Icon name="x" size={13} /></button>
  </header>
  <div class="body">
    {#if tools.panel === "network"}<NetworkPanel />
    {:else if tools.panel === "repeater"}<RepeaterPanel />
    {:else if tools.panel === "storage"}<StoragePanel />
    {:else if tools.panel === "cert"}<CertPanel />
    {:else if tools.panel === "decoder"}<DecoderPanel />
    {:else if tools.panel === "scripts"}<ScriptsPanel />
    {:else if tools.panel.startsWith("plugin:")}
      {@const p = plugins.panels.find((x) => `plugin:${x.key}` === tools.panel)}
      {#if p}{#key p.key}<PluginPanelHost panel={p} />{/key}{/if}
    {:else}<RulesPanel />{/if}
  </div>
</aside>

<style>
  .tools {
    position: relative;
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 320px;
    min-height: 0;
    margin-left: var(--k-content-margin);
    border-radius: var(--k-content-radius);
    background: var(--k-content-bg);
    box-shadow: var(--k-content-shadow);
    overflow: hidden;
    font-size: 0.95em;
  }
  .grip {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 6px;
    cursor: col-resize;
    z-index: 5;
  }
  .grip:hover {
    background: color-mix(in srgb, var(--k-accent) 35%, transparent);
  }
  header {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 6px 6px 10px;
    border-bottom: 1px solid var(--k-border);
    overflow-x: auto;
    scrollbar-width: none;
    flex: none;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 9px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--k-text-dim);
    white-space: nowrap;
  }
  .tab:hover {
    background: var(--k-hover);
    color: var(--k-text);
  }
  .tab.on {
    background: var(--k-tab-active);
    color: var(--k-text);
  }
  .fill {
    flex: 1;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  /* Paneller arasında ortak öğeler */
  .tools :global(.bar) {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--k-border);
    flex: none;
    flex-wrap: wrap;
  }
  .tools :global(.field) {
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--k-border);
    border-radius: 6px;
    background: var(--k-input);
    color: var(--k-text);
    font: inherit;
    min-width: 0;
  }
  .tools :global(textarea.field) {
    height: auto;
    padding: 6px 8px;
    resize: vertical;
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 0.92em;
    line-height: 1.45;
  }
  .tools :global(.btn) {
    height: 28px;
    padding: 0 10px;
    border: 1px solid var(--k-border);
    border-radius: 6px;
    background: var(--k-input);
    color: var(--k-text);
    white-space: nowrap;
  }
  .tools :global(.btn:hover:not(:disabled)) {
    background: var(--k-input-hover);
  }
  .tools :global(.btn.primary) {
    background: var(--k-accent);
    border-color: transparent;
    color: #fff;
  }
  .tools :global(.btn:disabled) {
    opacity: 0.5;
  }
  .tools :global(.chip) {
    height: 22px;
    padding: 0 8px;
    border: 1px solid var(--k-border);
    border-radius: 999px;
    background: transparent;
    color: var(--k-text-dim);
    font-size: 0.85em;
  }
  .tools :global(.chip.on) {
    background: color-mix(in srgb, var(--k-accent) 22%, transparent);
    color: var(--k-text);
    border-color: transparent;
  }
  .tools :global(.mono) {
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 0.9em;
  }
  .tools :global(.muted) {
    color: var(--k-text-dim);
  }
  .tools :global(.scroll) {
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
  }
  .tools :global(.kv) {
    display: grid;
    grid-template-columns: minmax(110px, 32%) 1fr;
    gap: 2px 10px;
    padding: 4px 12px 10px;
  }
  .tools :global(.kv > :nth-child(odd)) {
    color: var(--k-text-dim);
    overflow-wrap: anywhere;
  }
  .tools :global(.kv > :nth-child(even)) {
    overflow-wrap: anywhere;
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 0.9em;
    user-select: text;
  }
  .tools :global(h4) {
    margin: 10px 12px 4px;
    font-size: 0.78em;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--k-text-dim);
  }
  .tools :global(pre) {
    margin: 0;
    padding: 8px 12px;
    white-space: pre-wrap;
    word-break: break-all;
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 0.88em;
    user-select: text;
  }
  .tools :global(.empty) {
    padding: 24px;
    text-align: center;
    color: var(--k-text-dim);
  }
  .tools :global(.err) {
    color: #ff8a8a;
  }
</style>
