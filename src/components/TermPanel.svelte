<script lang="ts">
  // Kali terminal paneli: sayfanın sağına ya da altına yapışır. Ctrl+Shift+K ile açılıp kapanır.
  import { onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { app } from "../lib/store.svelte";
  import { t } from "../lib/i18n.svelte";
  import { isLinux } from "../lib/platform";
  import { isInternal } from "../lib/url";
  import { terms, termPanel, type TermKind } from "../lib/term.svelte";
  import { TOOL_GROUPS, PACKAGES, LINUX_TOOLS_PKG, packageCmd, parseTarget, fill, commandFor, type Tool } from "../lib/kali";

  type Status = { wsl: boolean; installed: boolean; distros: string[] };
  let status = $state<Status | null>(null);
  let mirrored = $state<boolean | null>(null);
  let box = $state<HTMLDivElement>();
  let menu = $state<"new" | "tools" | null>(null);
  // "Yeni terminal" menüsü sekme şeridinin içinde; şerit yatay kaydırıldığı için (overflow) menü orada kesilir.
  // Bu yüzden ekrana sabitlenir ve konumu düğmeden hesaplanır.
  let newMenuPos = $state({ top: 0, left: 0 });
  let query = $state("");
  let pick = $state(0);
  let editing = $state(false);
  let confirmMirror = $state(false);
  let busy = $state(false);
  let hint = $state("");
  let searchEl = $state<HTMLInputElement>();

  // Linux: eksik araçlar ve kurulum betiği (kurulumda gelmediyse, ör. AppImage).
  let tools = $state<{ missing: string[]; script: string | null }>({ missing: [], script: null });
  let toolsHidden = $state(false);

  async function refresh() {
    [status, mirrored] = await Promise.all([
      ipc.kaliStatus().catch(() => ({ wsl: false, installed: false, distros: [] })),
      ipc.kaliNetStatus().catch(() => false),
    ]);
    if (isLinux) tools = await ipc.toolsStatus().catch(() => ({ missing: [], script: null }));
  }

  async function installTools() {
    toolsHidden = true;
    await runCommand(packageCmd(LINUX_TOOLS_PKG, tools.script));
  }

  onMount(() => {
    void refresh();
    terms.onExit = (info) => {
      if (info.kind === "kali-install") void refresh();
    };
    const ro = new ResizeObserver(() => terms.fit(terms.active));
    if (box) ro.observe(box);
    return () => {
      ro.disconnect();
      terms.onExit = null;
    };
  });

  // Kali hazırsa panel ilk açıldığında bir terminal olsun.
  $effect(() => {
    if (status?.installed && terms.list.length === 0) void openKali();
  });

  $effect(() => {
    const id = terms.active;
    if (box && id != null) terms.attach(id, box);
  });

  // Hedef: elle girilmediyse aktif sekmeyi izler.
  $effect(() => {
    const url = app.activeTab?.url;
    if (!termPanel.pinned && url && !isInternal(url)) termPanel.target = url;
  });

  const target = $derived(parseTarget(termPanel.target));
  const active = $derived(terms.list.find((x) => x.id === terms.active));
  const isKali = (k: TermKind) => k === "kali" || k === "kali-root";
  const modeName = $derived(t(`net.mode.${app.netMode}`));

  function flash(text: string) {
    hint = text;
    setTimeout(() => (hint = ""), 4000);
  }

  async function openKali(kind: "kali" | "kali-root" = "kali") {
    menu = null;
    if (termPanel.routed && !mirrored) {
      confirmMirror = true;
      return;
    }
    await terms.open(kind, termPanel.routed ? app.activeWorkspace : null);
  }

  async function openOther(kind: TermKind) {
    menu = null;
    await terms.open(kind);
  }

  async function kaliTerminal(): Promise<number | null> {
    if (active && !active.exited && isKali(active.kind)) return active.id;
    const live = terms.list.find((x) => !x.exited && isKali(x.kind));
    if (live) {
      terms.active = live.id;
      return live.id;
    }
    if (!status?.installed) {
      flash(t("kali.need_install"));
      return null;
    }
    await openKali();
    return terms.active;
  }

  async function runCommand(cmd: string) {
    menu = null;
    const id = await kaliTerminal();
    if (id != null) terms.type(id, cmd);
  }

  async function runTool(tool: Tool) {
    const id = await kaliTerminal();
    if (id == null) return;
    const routed = !!terms.list.find((x) => x.id === id)?.net;
    const filled = fill(commandFor(tool, routed), target);
    menu = null;
    if (filled == null) return flash(t("kali.need_target"));
    terms.type(id, filled);
  }

  async function toggleRouted() {
    const next = !termPanel.routed;
    termPanel.setRouted(next);
    if (next && status?.installed) {
      if (!mirrored) confirmMirror = true;
      else await terms.open("kali", app.activeWorkspace);
    }
  }

  async function enableMirrored() {
    busy = true;
    try {
      await ipc.kaliEnableMirrored();
      // WSL kapandı: açık Kali oturumları bitti.
      for (const s of terms.list.filter((x) => isKali(x.kind))) terms.close(s.id);
      mirrored = true;
      confirmMirror = false;
      await terms.open("kali", termPanel.routed ? app.activeWorkspace : null);
    } catch (e) {
      flash(String(e));
    } finally {
      busy = false;
    }
  }

  // Araç arama
  type Item = { kind: "tool"; tool: Tool; group: string } | { kind: "pkg"; name: string; pkg: string };
  const items = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const all: Item[] = [
      ...TOOL_GROUPS.flatMap((g) => g.tools.map((tool) => ({ kind: "tool" as const, tool, group: g.id }))),
      ...PACKAGES.map((p) => ({ kind: "pkg" as const, ...p })),
    ];
    if (!q) return all;
    return all.filter((i) =>
      i.kind === "tool"
        ? i.tool.name.toLowerCase().includes(q) || t(`kali.g.${i.group}`).toLowerCase().includes(q)
        : i.pkg.includes(q) || t(`kali.pkg.${i.name}`).toLowerCase().includes(q),
    );
  });

  function preview(i: Item): string {
    if (i.kind === "pkg") return packageCmd(i.pkg, tools.script);
    const routed = !!(active?.net ?? termPanel.routed);
    return fill(commandFor(i.tool, routed), target) ?? commandFor(i.tool, routed);
  }

  function choose(i: Item) {
    if (i.kind === "pkg") void runCommand(packageCmd(i.pkg, tools.script));
    else void runTool(i.tool);
  }

  async function openTools() {
    menu = menu === "tools" ? null : "tools";
    query = "";
    pick = 0;
    if (menu) {
      await tick();
      searchEl?.focus();
    }
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") (pick = Math.min(pick + 1, items.length - 1)), e.preventDefault();
    else if (e.key === "ArrowUp") (pick = Math.max(pick - 1, 0)), e.preventDefault();
    else if (e.key === "Enter" && items[pick]) choose(items[pick]);
    else if (e.key === "Escape") {
      menu = null;
      terms.focus(terms.active);
    }
  }

  function startResize(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const right = termPanel.dock === "right";
    const start = right ? e.clientX : e.clientY;
    const size = right ? termPanel.width : termPanel.height;
    const move = (ev: PointerEvent) => termPanel.resize(size + (start - (right ? ev.clientX : ev.clientY)));
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      terms.fit(terms.active);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if (menu && !(e.target as HTMLElement).closest(".toolmenu, .pop-anchor")) menu = null;
  }}
/>

<section
  class="term"
  class:bottom={termPanel.dock === "bottom"}
  style:width={termPanel.dock === "right" ? `${termPanel.width}px` : null}
  style:height={termPanel.dock === "bottom" ? `${termPanel.height}px` : null}
>
  <div class="grip" role="separator" aria-orientation={termPanel.dock === "right" ? "vertical" : "horizontal"} onpointerdown={startResize}></div>

  <header>
    <div class="tabs">
      {#each terms.list as s (s.id)}
        <div class="ttab" class:on={terms.active === s.id} class:dead={s.exited} class:net={s.net}>
          <button class="tname" onclick={() => (terms.active = s.id)}>
            <Icon name={s.net === "tor" ? "onion" : s.net ? "shield" : "terminal"} size={12} />{s.title}
          </button>
          <button class="tx" aria-label={t("tab.close")} onclick={() => terms.close(s.id)}><Icon name="x" size={11} /></button>
        </div>
      {/each}
      <div class="pop-anchor">
        <button
          class="ib"
          title={t("kali.new_terminal")}
          onclick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            newMenuPos = { top: r.bottom + 4, left: r.left };
            menu = menu === "new" ? null : "new";
          }}><Icon name="plus" size={14} /></button>
        {#if menu === "new"}
          <div class="menu" style:top="{newMenuPos.top}px" style:left="{newMenuPos.left}px">
            {#if isLinux}
              <!-- Linux: Kuzgun'un çalıştığı sistemin kendi kabuğu. -->
              <button onclick={() => openKali("kali")}>{t("kali.shell")}</button>
              <button onclick={() => openKali("kali-root")}>{t("kali.shell_root")}</button>
            {:else}
              <button disabled={!status?.installed} onclick={() => openKali("kali")}>Kali</button>
              <button disabled={!status?.installed} onclick={() => openKali("kali-root")}>Kali (root)</button>
              <button onclick={() => openOther("powershell")}>PowerShell</button>
              <button onclick={() => openOther("cmd")}>cmd</button>
            {/if}
          </div>
        {/if}
      </div>
    </div>
    <button
      class="chip netchip"
      class:on={termPanel.routed}
      title={termPanel.routed ? t("kali.net_on_hint", { mode: modeName }) : t("kali.net_off_hint")}
      onclick={toggleRouted}
    >
      <Icon name={termPanel.routed ? (app.netMode === "tor" ? "onion" : "shield") : "globe"} size={12} />
      {termPanel.routed ? t("kali.net_on", { mode: modeName }) : t("kali.net_off")}
    </button>
    <button class="ib" title={termPanel.dock === "right" ? t("kali.dock_bottom") : t("kali.dock_right")} onclick={() => termPanel.setDock(termPanel.dock === "right" ? "bottom" : "right")}>
      <Icon name={termPanel.dock === "right" ? "panel-bottom" : "panel-right"} size={14} />
    </button>
    <button class="ib" title={t("kali.close_panel")} onclick={() => termPanel.toggle(false)}><Icon name="x" size={13} /></button>
  </header>

  <div class="sub">
    {#if editing}
      <input
        class="tin"
        value={termPanel.target}
        placeholder="example.com"
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key === "Enter" || e.key === "Escape") {
            if (e.key === "Enter") {
              termPanel.target = (e.target as HTMLInputElement).value;
              termPanel.pinned = true;
            }
            editing = false;
          }
        }}
        onblur={() => (editing = false)}
        {@attach (el) => el.focus()}
      />
    {:else}
      <button class="target" title={t("kali.target_hint")} onclick={() => (editing = true)}>
        <Icon name="target" size={12} />
        <span class="tval">{target.host || t("kali.no_target")}</span>
      </button>
      {#if termPanel.pinned}
        <button class="ib small" title={t("kali.follow_tab")} onclick={() => (termPanel.pinned = false)}><Icon name="refresh" size={12} /></button>
      {/if}
    {/if}
    <span class="fill"></span>
    {#if hint}<span class="hint">{hint}</span>{/if}
    <div class="pop-anchor">
      <button class="chip tools" class:on={menu === "tools"} onclick={openTools}>
        <Icon name="sliders" size={12} />{t("kali.tools")}<Icon name="chevron-down" size={11} />
      </button>
    </div>
  </div>

  {#if menu === "tools"}
    <div class="toolmenu" role="listbox">
      <input class="search" bind:this={searchEl} bind:value={query} oninput={() => (pick = 0)} onkeydown={onSearchKey} placeholder={t("kali.search_tools")} spellcheck="false" />
      <div class="list">
        {#each items as item, i (item.kind === "tool" ? `t:${item.tool.name}` : `p:${item.pkg}`)}
          {#if i === 0 || (item.kind === "tool" ? item.group : "pkg") !== (items[i - 1].kind === "tool" ? (items[i - 1] as { group: string }).group : "pkg")}
            <div class="ghead">{item.kind === "tool" ? t(`kali.g.${item.group}`) : t("kali.g.packages")}</div>
          {/if}
          <button class="item" class:on={i === pick} onmouseenter={() => (pick = i)} onclick={() => choose(item)}>
            <span class="iname">{item.kind === "tool" ? item.tool.name : t(`kali.pkg.${item.name}`)}{#if item.kind === "tool" && item.tool.gui}<small>GUI</small>{/if}</span>
            <code>{preview(item)}</code>
          </button>
        {:else}
          <div class="none">—</div>
        {/each}
      </div>
      <div class="foot">{t("kali.tools_foot")}</div>
    </div>
  {/if}

  {#if confirmMirror}
    <div class="notice">
      <p>{t("kali.mirror_text")}</p>
      <div class="row">
        <button class="primary" disabled={busy} onclick={enableMirrored}>{busy ? t("kali.mirror_busy") : t("kali.mirror_ok")}</button>
        <button class="ghost" onclick={() => { confirmMirror = false; termPanel.setRouted(false); }}>{t("kali.cancel")}</button>
      </div>
    </div>
  {/if}

  {#if isLinux && tools.missing.length > 0 && !toolsHidden}
    <div class="notice">
      <p>{t("kali.tools_missing", { n: tools.missing.length, list: tools.missing.slice(0, 6).join(", ") + (tools.missing.length > 6 ? "…" : "") })}</p>
      <div class="row">
        <button class="primary" onclick={installTools}>{t("kali.tools_install")}</button>
        <button class="ghost" onclick={() => (toolsHidden = true)}>{t("kali.cancel")}</button>
      </div>
    </div>
  {/if}

  <div class="screen" bind:this={box}></div>

  {#if terms.list.length === 0}
    <div class="empty">
      {#if status === null}
        <p class="dim">{t("kali.checking")}</p>
      {:else if !status.installed}
        <Icon name="terminal" size={28} />
        <h3>{status.wsl ? t("kali.not_installed") : t("kali.no_wsl")}</h3>
        <p>{status.wsl ? t("kali.install_text") : t("kali.install_text_wsl")}</p>
        <button class="primary" onclick={() => openOther("kali-install")}>{t("kali.install")}</button>
        <small>{t("kali.install_note")}</small>
      {:else}
        <p class="dim">{t("kali.empty")}</p>
      {/if}
    </div>
  {/if}
</section>

<style>
  .term {
    position: relative;
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    margin-left: var(--k-content-margin);
    border-radius: var(--k-content-radius);
    background: #0b0d12;
    box-shadow: var(--k-content-shadow);
    overflow: hidden;
    font-size: 0.9em;
    color: var(--k-text);
  }
  .term.bottom {
    margin-left: 0;
    margin-top: var(--k-content-margin);
  }
  .grip {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 6px;
    cursor: col-resize;
    z-index: 6;
  }
  .term.bottom .grip {
    right: 0;
    bottom: auto;
    width: auto;
    height: 6px;
    cursor: row-resize;
  }
  .grip:hover {
    background: color-mix(in srgb, var(--k-accent) 35%, transparent);
  }
  header,
  .sub {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px 0 8px;
    flex: none;
    background: var(--k-content-bg);
  }
  header {
    height: 36px;
  }
  .sub {
    height: 32px;
    border-top: 1px solid color-mix(in srgb, var(--k-border) 50%, transparent);
    border-bottom: 1px solid var(--k-border);
  }
  .tabs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 2px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .ttab {
    display: flex;
    align-items: center;
    height: 26px;
    border-radius: 7px;
    color: var(--k-text-dim);
    flex: none;
  }
  .ttab.on {
    background: var(--k-tab-active);
    color: var(--k-text);
  }
  .ttab.net :global(svg) {
    color: #b38cff;
  }
  .ttab.dead .tname {
    opacity: 0.5;
    text-decoration: line-through;
  }
  .tname {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 4px 0 9px;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    white-space: nowrap;
  }
  .tx,
  .ib {
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--k-text-dim);
    flex: none;
  }
  .tx {
    width: 20px;
    height: 20px;
    margin-right: 3px;
    opacity: 0.6;
  }
  .ib {
    width: 26px;
    height: 26px;
  }
  .ib.small {
    width: 22px;
    height: 22px;
  }
  .tx:hover,
  .ib:hover {
    background: var(--k-hover);
    color: var(--k-text);
    opacity: 1;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 9px;
    border: 1px solid var(--k-border);
    border-radius: 12px;
    background: transparent;
    color: var(--k-text-dim);
    font: inherit;
    font-size: 0.92em;
    white-space: nowrap;
    flex: none;
  }
  .chip:hover {
    color: var(--k-text);
    border-color: color-mix(in srgb, var(--k-accent) 60%, var(--k-border));
  }
  .chip.on {
    border-color: var(--k-accent);
    background: color-mix(in srgb, var(--k-accent) 18%, transparent);
    color: var(--k-text);
  }
  .netchip.on {
    border-color: #b38cff;
    background: color-mix(in srgb, #b38cff 16%, transparent);
  }
  .target {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 60%;
    height: 24px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--k-text);
    font: 0.95em "Cascadia Mono", Consolas, monospace;
  }
  .target:hover {
    background: var(--k-hover);
  }
  .target :global(svg) {
    color: var(--k-accent);
    flex: none;
  }
  .tval {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tin {
    flex: 1;
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--k-accent);
    border-radius: 6px;
    background: var(--k-input);
    color: var(--k-text);
    font: 0.95em "Cascadia Mono", Consolas, monospace;
    outline: none;
  }
  .fill {
    flex: 1;
  }
  .hint {
    color: #ffb35c;
    font-size: 0.9em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pop-anchor {
    position: relative;
    flex: none;
  }
  .menu {
    position: fixed;
    z-index: 20;
    min-width: 150px;
    padding: 4px;
    border: 1px solid var(--k-border);
    border-radius: 9px;
    background: var(--k-popup);
    box-shadow: var(--k-popup-shadow);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    text-align: left;
  }
  .menu button:hover:not(:disabled) {
    background: var(--k-hover);
  }
  .menu button:disabled {
    opacity: 0.4;
  }
  .toolmenu {
    position: absolute;
    top: 70px;
    right: 8px;
    z-index: 20;
    width: min(460px, calc(100% - 16px));
    max-height: calc(100% - 80px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--k-border);
    border-radius: 10px;
    background: var(--k-popup);
    box-shadow: var(--k-popup-shadow);
    overflow: hidden;
  }
  .search {
    height: 36px;
    padding: 0 12px;
    border: 0;
    border-bottom: 1px solid var(--k-border);
    background: transparent;
    color: var(--k-text);
    font: inherit;
    outline: none;
    flex: none;
  }
  .list {
    overflow-y: auto;
    padding: 4px;
  }
  .ghead {
    padding: 8px 8px 3px;
    font-size: 0.78em;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--k-text-dim);
  }
  .item {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 6px 8px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    text-align: left;
  }
  .item.on {
    background: var(--k-hover);
  }
  .iname {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 500;
  }
  .iname small {
    padding: 0 5px;
    border-radius: 4px;
    background: var(--k-input);
    color: var(--k-text-dim);
    font-size: 0.75em;
  }
  .item code {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--k-text-dim);
    font: 0.85em "Cascadia Mono", Consolas, monospace;
  }
  .none {
    padding: 14px;
    text-align: center;
    color: var(--k-text-dim);
  }
  .foot {
    padding: 6px 12px;
    border-top: 1px solid var(--k-border);
    color: var(--k-text-dim);
    font-size: 0.8em;
    flex: none;
  }
  .notice {
    margin: 8px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, #b38cff 50%, var(--k-border));
    border-radius: 9px;
    background: color-mix(in srgb, #b38cff 10%, var(--k-content-bg));
    flex: none;
  }
  .notice p {
    margin: 0 0 8px;
    line-height: 1.45;
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .primary,
  .ghost {
    height: 30px;
    padding: 0 14px;
    border-radius: 8px;
    font: inherit;
    font-weight: 600;
  }
  .primary {
    border: 0;
    background: var(--k-accent);
    color: #fff;
  }
  .primary:disabled {
    opacity: 0.6;
  }
  .ghost {
    border: 1px solid var(--k-border);
    background: transparent;
    color: var(--k-text);
  }
  .screen {
    flex: 1;
    min-height: 0;
    padding: 6px 0 2px 10px;
  }
  .empty {
    position: absolute;
    inset: 68px 0 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 20px;
    text-align: center;
    color: var(--k-text);
  }
  .empty :global(svg) {
    color: var(--k-accent);
  }
  .empty h3 {
    margin: 0;
    font-size: 1.05em;
  }
  .empty p {
    max-width: 380px;
    margin: 0;
    line-height: 1.5;
    color: var(--k-text-dim);
  }
  .empty small {
    max-width: 380px;
    color: var(--k-text-dim);
    font-size: 0.85em;
  }
  .dim {
    color: var(--k-text-dim);
  }
</style>
