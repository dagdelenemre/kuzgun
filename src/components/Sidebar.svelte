<script lang="ts">
  import Icon from "./Icon.svelte";
  import TabItem from "./TabItem.svelte";
  import NavButtons from "./NavButtons.svelte";
  import AddressBar from "./AddressBar.svelte";
  import WorkspaceBar from "./WorkspaceBar.svelte";
  import NetBadge from "./NetBadge.svelte";
  import { app } from "../lib/store.svelte";
  import { runAction } from "../lib/actions";
  import { t } from "../lib/i18n.svelte";
  import { tabDragStart, tabDrop } from "../lib/dnd";

  const cfg = $derived(app.config!.layout);
  const activeId = $derived(app.activeTab?.id);
</script>

<aside class="sidebar">
  <div class="top" data-tauri-drag-region>
    {#if cfg.show_nav_buttons}<NavButtons />{/if}
    <span class="spacer" data-tauri-drag-region></span>
    <button class="icon-btn" title={t("palette.open")} onclick={() => runAction("palette.open")}>
      <Icon name="command" />
    </button>
  </div>

  {#if cfg.show_address_bar}
    <div class="addr"><AddressBar /></div>
  {/if}

  {#if app.pinned.length}
    <div class="pinned">
      {#each app.pinned as tab (tab.id)}
        <TabItem {tab} active={tab.id === activeId} split={!!app.split?.tabs.includes(tab.id)} compact ondragstart={tabDragStart(tab.id)} ondrop={tabDrop(tab.id)} />
      {/each}
    </div>
  {/if}

  <div class="ws-name" style:--ws-color={app.workspace?.color}>
    <span class="ws-dot"></span>{app.workspace?.name}
  </div>

  <div class="tabs" role="tablist">
    <button class="newtab" onclick={() => runAction("tab.new")}>
      <Icon name="plus" size={14} /> <span>{t("tab.new")}</span>
    </button>
    {#each app.unpinned as tab (tab.id)}
      <TabItem {tab} active={tab.id === activeId} split={!!app.split?.tabs.includes(tab.id)} ondragstart={tabDragStart(tab.id)} ondrop={tabDrop(tab.id)} />
    {/each}
  </div>

  <div class="bottom">
    <WorkspaceBar />
    <span class="spacer"></span>
    <NetBadge />
    <button class="icon-btn" title={`${t("kali.open")} (Ctrl+Shift+K)`} onclick={() => runAction("kali.open")}>
      <Icon name="terminal" />
    </button>
    <button class="icon-btn" title={t("settings.open")} onclick={() => runAction("settings.open")}>
      <Icon name="settings" />
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: var(--k-sidebar-width);
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px 8px 8px;
    min-height: 0;
    background: var(--k-sidebar);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 34px;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .addr {
    display: flex;
  }
  .pinned {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(44px, 1fr));
    gap: 6px;
  }
  .pinned :global(.tab) {
    background: var(--k-pinned);
    height: 38px;
  }
  .ws-name {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 10px;
    font-size: 0.85em;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--k-text-dim);
  }
  .ws-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ws-color);
  }
  .tabs {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    scrollbar-width: thin;
  }
  .newtab {
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--k-tab-height);
    padding: 0 10px;
    border: 0;
    border-radius: var(--k-radius);
    background: transparent;
    color: var(--k-text-dim);
    font: inherit;
    text-align: left;
    flex: none;
  }
  .newtab:hover {
    background: var(--k-hover);
    color: var(--k-text);
  }
  .bottom {
    display: flex;
    align-items: center;
    gap: 4px;
  }
</style>
