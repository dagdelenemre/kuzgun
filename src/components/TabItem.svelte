<script lang="ts">
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { t } from "../lib/i18n.svelte";
  import { hostOf, internalIcon, internalTitle, isInternal } from "../lib/url";
  import type { Tab } from "../lib/types";

  let {
    tab,
    active,
    compact = false,
    split = false,
    orientation = "vertical",
    ondragstart,
    ondrop,
  }: {
    tab: Tab;
    active: boolean;
    compact?: boolean;
    /** Bölünmüş görünümün üyesi mi */
    split?: boolean;
    orientation?: "vertical" | "horizontal";
    ondragstart?: (e: DragEvent) => void;
    ondrop?: (e: DragEvent) => void;
  } = $props();

  const internal = $derived(isInternal(tab.url));
  const title = $derived(internal ? internalTitle(tab.url) : tab.title || hostOf(tab.url) || tab.url);
  const sleeping = $derived(tab.state === "suspended" || tab.state === "discarded");

  function onMouseDown(e: MouseEvent) {
    if (e.button === 1) {
      e.preventDefault();
      ipc.tabClose(tab.id);
    }
  }
</script>

<div
  class="tab {orientation}"
  class:active
  class:compact
  class:split
  class:sleeping
  class:loading={tab.loading}
  role="tab"
  tabindex="-1"
  aria-selected={active}
  title={sleeping ? `${title} — ${t(tab.state === "suspended" ? "tab.state.suspended" : "tab.state.discarded")}` : title}
  draggable="true"
  onclick={() => ipc.tabActivate(tab.id)}
  onmousedown={onMouseDown}
  onkeydown={() => {}}
  {ondragstart}
  ondragover={(e) => e.preventDefault()}
  {ondrop}
>
  <span class="fav">
    {#if tab.loading}
      <span class="spinner"></span>
    {:else if tab.favicon}
      <img src={tab.favicon} alt="" />
    {:else}
      <Icon name={internal ? internalIcon(tab.url) : "globe"} size={14} />
    {/if}
  </span>
  {#if !compact}
    <span class="title">{title}</span>
    {#if tab.audible || tab.muted}
      <button
        class="icon-btn mini"
        title={t("tab.mute")}
        onclick={(e) => {
          e.stopPropagation();
          ipc.tabMute(tab.id, !tab.muted);
        }}><Icon name={tab.muted ? "volume-x" : "volume"} size={13} /></button
      >
    {/if}
    {#if !tab.pinned}
      <button
        class="icon-btn mini close"
        title={t("tab.close")}
        onclick={(e) => {
          e.stopPropagation();
          ipc.tabClose(tab.id);
        }}><Icon name="x" size={13} /></button
      >
    {/if}
  {/if}
</div>

<style>
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--k-tab-height);
    padding: 0 6px 0 10px;
    border-radius: var(--k-radius);
    color: var(--k-text-dim);
    cursor: default;
    user-select: none;
    transition: background var(--k-anim), color var(--k-anim), opacity var(--k-anim);
    min-width: 0;
  }
  .tab:hover {
    background: var(--k-hover);
    color: var(--k-text);
  }
  .tab.active {
    background: var(--k-tab-active);
    color: var(--k-text);
    box-shadow: var(--k-tab-active-shadow);
  }
  .tab.horizontal {
    flex: 1 1 200px;
    max-width: 220px;
    min-width: 48px;
  }
  .tab.split::before {
    content: "";
    position: absolute;
    left: 2px;
    top: 7px;
    bottom: 7px;
    width: 3px;
    border-radius: 3px;
    background: var(--k-accent);
  }
  .tab.horizontal.split::before {
    left: 10px;
    right: 10px;
    top: auto;
    bottom: 1px;
    width: auto;
    height: 2px;
  }
  .tab.compact {
    justify-content: center;
    padding: 0;
    width: 100%;
  }
  .tab.sleeping .fav,
  .tab.sleeping .title {
    opacity: 0.55;
  }
  .fav {
    flex: none;
    width: 16px;
    height: 16px;
    display: grid;
    place-items: center;
  }
  .fav img {
    width: 16px;
    height: 16px;
    border-radius: 3px;
    object-fit: contain;
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    mask-image: linear-gradient(90deg, #000 85%, transparent);
  }
  .close {
    opacity: 0;
  }
  .tab:hover .close,
  .tab.active .close {
    opacity: 1;
  }
  .spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--k-border);
    border-top-color: var(--k-accent);
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
