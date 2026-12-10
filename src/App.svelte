<script lang="ts">
  import { onMount } from "svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import TabStrip from "./components/TabStrip.svelte";
  import ContentArea from "./components/ContentArea.svelte";
  import WindowControls from "./components/WindowControls.svelte";
  import NavButtons from "./components/NavButtons.svelte";
  import AddressBar from "./components/AddressBar.svelte";
  import Icon from "./components/Icon.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import NetBadge from "./components/NetBadge.svelte";
  import ToolsPanel from "./components/tools/ToolsPanel.svelte";
  import TermPanel from "./components/TermPanel.svelte";
  import DefaultBrowserBar from "./components/DefaultBrowserBar.svelte";
  import UpdateBar from "./components/UpdateBar.svelte";
  import { updates } from "./lib/update.svelte";
  import { defaultBrowser } from "./lib/defaultbrowser.svelte";
  import { termPanel } from "./lib/term.svelte";
  import { tools } from "./lib/tools.svelte";
  import { loadPlugins } from "./lib/plugins.svelte";
  import { toasts } from "./lib/notify.svelte";
  import { app } from "./lib/store.svelte";
  import { events, ipc } from "./lib/ipc";
  import { registerBuiltins, runAction } from "./lib/actions";
  import { closePalette, initPalette, searchLibrary } from "./lib/palette";
  import { buildKeymap, comboFromEvent } from "./lib/keys";
  import { t } from "./lib/i18n.svelte";
  import { internalTitle, isInternal } from "./lib/url";

  let ready = $state(false);
  const keymap = $derived(buildKeymap(app.config?.keybindings ?? {}));

  onMount(() => {
    // Dinleyiciler bileşenle birlikte kaldırılır (sıcak yeniden yüklemede çift tetiklenmesin).
    const unlisten: (() => void)[] = [];
    let destroyed = false;
    (async () => {
      registerBuiltins();
      unlisten.push(...(await app.init()));
      unlisten.push(...(await tools.init()));
      initPalette();
      // İçerik sayfası odaktayken basılan kısayollar Rust'tan "action" olayı olarak gelir.
      unlisten.push(await events.on<{ action: string }>("action", ({ action }) => runAction(action)));
      if (destroyed) unlisten.forEach((f) => f());
      else {
        ready = true;
        loadPlugins();
        // Pencere açılışta odağı kendinde tutar: kısayollar hemen çalışsın diye odağı yerleştir.
        ipc.focusContent();
      }
    })();
    return () => {
      destroyed = true;
      unlisten.forEach((f) => f());
    };
  });

  function onKeydown(e: KeyboardEvent) {
    if (app.palette) return; // palet kendi tuşlarını yönetir
    const combo = comboFromEvent(e);
    if (!combo) return;
    const action = keymap.get(combo);
    if (!action) return;
    // Değiştiricisiz kısayollar metin kutusunda yazmayı engellemesin.
    const typing = (e.target as HTMLElement).closest("input, textarea, [contenteditable]");
    if (typing && !/^(ctrl|alt|meta)\+|^f\d+$/.test(combo)) return;
    // Terminalde Ctrl+harf kabuğa aittir (Ctrl+W kelime siler, Ctrl+R geçmiş arar…); yalnızca Ctrl+Shift / Alt / F kısayolları çalışır.
    if ((e.target as HTMLElement).closest(".xterm") && /^ctrl\+[^+]+$/.test(combo) && combo !== "ctrl+tab") return;
    e.preventDefault();
    runAction(action);
  }

  const layout = $derived(app.config?.layout);
  const title = $derived(
    !app.activeTab ? t("app.name") : isInternal(app.activeTab.url) ? internalTitle(app.activeTab.url) : app.activeTab.title,
  );
</script>

<svelte:window onkeydown={onKeydown} />

{#if ready && layout}
  {#if layout.tabs === "vertical"}
    <div class="shell vertical" class:right={layout.sidebar_position === "right"}>
      {#if !app.sidebarHidden}<Sidebar />{/if}
      <main class="main">
        <div class="topbar" data-tauri-drag-region>
          {#if app.sidebarHidden}
            <button class="icon-btn" title={t("sidebar.toggle")} onclick={() => runAction("sidebar.toggle")}>
              <Icon name="sidebar" />
            </button>
            {#if layout.show_nav_buttons}<NavButtons />{/if}
            <div class="addr"><AddressBar /></div>
          {:else}
            <span class="title" data-tauri-drag-region>{title}</span>
          {/if}
          <WindowControls />
        </div>
        {#if updates.bar}<UpdateBar />{/if}
        {#if defaultBrowser.bar}<DefaultBrowserBar />{/if}
        <div class="work">
          <div class="stage" class:bottom={termPanel.dock === "bottom"}>
            <ContentArea />
            {#if termPanel.open}<TermPanel />{/if}
          </div>
          {#if tools.open}<ToolsPanel />{/if}
        </div>
      </main>
    </div>
  {:else}
    <div class="shell horizontal">
      <TabStrip />
      {#if layout.show_address_bar || layout.show_nav_buttons}
        <div class="toolbar">
          {#if layout.show_nav_buttons}<NavButtons />{/if}
          {#if layout.show_address_bar}<AddressBar />{/if}
          <NetBadge />
          <button class="icon-btn" title={`${t("kali.open")} (Ctrl+Shift+K)`} onclick={() => runAction("kali.open")}>
            <Icon name="terminal" />
          </button>
          <button class="icon-btn" title={t("palette.open")} onclick={() => runAction("palette.open")}>
            <Icon name="command" />
          </button>
          <button class="icon-btn" title={t("settings.open")} onclick={() => runAction("settings.open")}>
            <Icon name="settings" />
          </button>
        </div>
      {/if}
      <div class="main">
        {#if updates.bar}<UpdateBar />{/if}
        {#if defaultBrowser.bar}<DefaultBrowserBar />{/if}
        <div class="work">
          <div class="stage" class:bottom={termPanel.dock === "bottom"}>
            <ContentArea />
            {#if termPanel.open}<TermPanel />{/if}
          </div>
          {#if tools.open}<ToolsPanel />{/if}
        </div>
      </div>
    </div>
  {/if}

  <!-- Bildirim: içerik alanı yerel bir pencere olduğu için kabuğun üst şeridinde gösterilir. -->
  {#if toasts.list.length}
    {@const toast = toasts.list[toasts.list.length - 1]}
    {#key toast.id}<div class="toast" role="status" title={toast.text}>{toast.text}</div>{/key}
  {/if}

  {#if app.palette}
    <div
      class="palette-backdrop"
      role="presentation"
      onmousedown={(e) => {
        if (e.target === e.currentTarget) closePalette();
      }}
    >
      <CommandPalette
        items={app.palette.items}
        query={app.palette.query}
        search={searchLibrary}
        onclose={(choice) => closePalette(choice)}
      />
    </div>
  {/if}
{/if}

<style>
  .shell {
    height: 100vh;
    display: flex;
    overflow: hidden;
  }
  .shell.vertical.right {
    flex-direction: row-reverse;
  }
  .shell.horizontal {
    flex-direction: column;
  }
  .main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 0 var(--k-content-margin) var(--k-content-margin);
  }
  .shell.vertical .main {
    padding-left: 0;
  }
  .shell.vertical.right .main {
    padding-left: var(--k-content-margin);
    padding-right: 0;
  }
  .shell.vertical.right :global(.sidebar) {
    padding-left: 8px;
  }
  .topbar {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 34px;
    flex: none;
    margin-right: calc(var(--k-content-margin) * -1);
  }
  .shell.vertical.right .topbar {
    margin-right: 0;
    margin-left: calc(var(--k-content-margin) * -1);
  }
  .topbar .title {
    flex: 1;
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--k-text-dim);
    font-size: 0.9em;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    padding: 0 12px;
  }
  .topbar .addr {
    flex: 1;
    display: flex;
    max-width: 760px;
    margin: 0 auto;
  }
  .toast {
    position: fixed;
    top: 4px;
    right: 150px;
    z-index: 1100;
    max-width: 50vw;
    height: 28px;
    display: flex;
    align-items: center;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    padding: 0 14px;
    border-radius: var(--k-radius);
    background: var(--k-popup);
    border: 1px solid var(--k-border);
    box-shadow: var(--k-popup-shadow);
    animation: fade 140ms ease;
  }
  .work {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .stage {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
  }
  .stage.bottom {
    flex-direction: column;
  }
  .shell.vertical.right .work {
    flex-direction: row-reverse;
  }
  .shell.vertical.right .work :global(.tools) {
    margin-left: 0;
    margin-right: var(--k-content-margin);
  }
  .palette-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 14vh;
    background: var(--k-overlay-dim);
    animation: fade 120ms ease;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 42px;
    padding: 0 calc(var(--k-content-margin) + 2px);
    flex: none;
  }
</style>
