<script lang="ts">
  import Icon from "./Icon.svelte";
  import TabItem from "./TabItem.svelte";
  import WorkspaceBar from "./WorkspaceBar.svelte";
  import WindowControls from "./WindowControls.svelte";
  import { app } from "../lib/store.svelte";
  import { runAction } from "../lib/actions";
  import { t } from "../lib/i18n.svelte";
  import { tabDragStart, tabDrop } from "../lib/dnd";

  const activeId = $derived(app.activeTab?.id);
</script>

<!-- Yatay yerleşim: başlık çubuğu = sekme şeridi -->
<div class="strip" data-tauri-drag-region>
  <div class="ws"><WorkspaceBar /></div>
  <div class="tabs" role="tablist" data-tauri-drag-region>
    {#each app.pinned as tab (tab.id)}
      <div class="pin">
        <TabItem {tab} active={tab.id === activeId} split={!!app.split?.tabs.includes(tab.id)} compact ondragstart={tabDragStart(tab.id)} ondrop={tabDrop(tab.id)} />
      </div>
    {/each}
    {#each app.unpinned as tab (tab.id)}
      <TabItem
        {tab}
        active={tab.id === activeId}
        split={!!app.split?.tabs.includes(tab.id)}
        orientation="horizontal"
        ondragstart={tabDragStart(tab.id)}
        ondrop={tabDrop(tab.id)}
      />
    {/each}
    <button class="icon-btn" title={t("tab.new")} onclick={() => runAction("tab.new")}><Icon name="plus" /></button>
    <span class="fill" data-tauri-drag-region></span>
  </div>
  <WindowControls />
</div>

<style>
  .strip {
    display: flex;
    align-items: stretch;
    height: 40px;
    padding-left: 6px;
    flex: none;
  }
  .ws {
    display: flex;
    align-items: center;
    padding-right: 6px;
    margin-right: 4px;
    border-right: 1px solid var(--k-border);
  }
  .tabs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 6px;
    overflow: hidden;
  }
  .pin {
    width: 40px;
    flex: none;
  }
  .fill {
    flex: 1;
    align-self: stretch;
  }
</style>
