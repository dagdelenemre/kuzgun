<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/store.svelte";
  import { ipc } from "../lib/ipc";
  import { runAction } from "../lib/actions";
  import { t } from "../lib/i18n.svelte";

  let { orientation = "horizontal" }: { orientation?: "horizontal" | "vertical" } = $props();
</script>

<div class="wsbar {orientation}">
  {#each app.workspaces as ws, i (ws.id)}
    <button
      class="ws"
      class:active={ws.id === app.activeWorkspace}
      style:--ws-color={ws.color}
      title={`${ws.name}  (Ctrl+Alt+${i + 1})`}
      onclick={() => ipc.workspaceActivate(ws.id)}
    >
      <span class="dot">{ws.icon && ws.icon !== "●" ? ws.icon : ""}</span>
    </button>
  {/each}
  <button class="icon-btn mini" title={t("workspace.new")} onclick={() => runAction("workspace.new")}>
    <Icon name="plus" size={13} />
  </button>
</div>

<style>
  .wsbar {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .wsbar.vertical {
    flex-direction: column;
  }
  .ws {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 8px;
    background: transparent;
    transition: background var(--k-anim);
  }
  .ws:hover {
    background: var(--k-hover);
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--ws-color);
    opacity: 0.45;
    font-size: 11px;
    line-height: 10px;
    display: grid;
    place-items: center;
    transition: all var(--k-anim);
  }
  .ws.active .dot {
    opacity: 1;
    width: 14px;
    height: 14px;
    box-shadow: 0 0 10px color-mix(in srgb, var(--ws-color) 60%, transparent);
  }
</style>
