<script lang="ts">
  // Geçmiş ve yer imleri sayfası (kuzgun:history, kuzgun:bookmarks). Kabukta çizilir.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { app } from "../lib/store.svelte";
  import { t, language } from "../lib/i18n.svelte";
  import { openInput, runAction } from "../lib/actions";
  import { hostOf } from "../lib/url";
  import type { Bookmark, HistoryEntry } from "../lib/types";

  let { mode }: { mode: "history" | "bookmarks" } = $props();

  const PAGE = 100;
  let q = $state("");
  let history = $state<HistoryEntry[]>([]);
  let bookmarks = $state<Bookmark[]>([]);
  let hasMore = $state(false);
  let confirmClear = $state(false);
  let profiles = $state<[string, string][]>([]);
  let profile = $state("Default");
  let importMsg = $state<string | null>(null);
  let importing = $state(false);

  async function load(reset = true) {
    if (mode === "history") {
      const rows = await ipc.historyList(q, reset ? 0 : history.length, PAGE);
      history = reset ? rows : [...history, ...rows];
      hasMore = rows.length === PAGE;
    } else {
      bookmarks = await ipc.bookmarkList(q);
    }
  }

  $effect(() => {
    void mode;
    void q;
    void app.bookmarksVersion;
    const timer = setTimeout(() => load(true), 120);
    return () => clearTimeout(timer);
  });

  onMount(async () => {
    profiles = await ipc.braveProfiles().catch(() => []);
    if (profiles.length && !profiles.some(([d]) => d === profile)) profile = profiles[0][0];
  });

  function open(e: MouseEvent, url: string) {
    if (e.button === 1 || e.ctrlKey) ipc.tabCreate(url, { activate: false, afterActive: true });
    else openInput(url, false);
  }

  const locale = $derived(language() === "tr" ? "tr-TR" : "en-US");

  function dayLabel(ms: number): string {
    const d = new Date(ms);
    const today = new Date();
    const y = new Date(today);
    y.setDate(today.getDate() - 1);
    if (d.toDateString() === today.toDateString()) return t("history.today");
    if (d.toDateString() === y.toDateString()) return t("history.yesterday");
    return d.toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  }

  const historyGroups = $derived.by(() => {
    const groups: { label: string; items: HistoryEntry[] }[] = [];
    for (const h of history) {
      const label = dayLabel(h.lastVisit);
      const g = groups[groups.length - 1];
      if (g && g.label === label) g.items.push(h);
      else groups.push({ label, items: [h] });
    }
    return groups;
  });

  const bookmarkGroups = $derived.by(() => {
    const map = new Map<string, Bookmark[]>();
    for (const b of bookmarks) {
      const k = b.folder || t("library.unsorted");
      map.set(k, [...(map.get(k) ?? []), b]);
    }
    return [...map.entries()];
  });

  async function clearAll() {
    if (!confirmClear) {
      confirmClear = true;
      setTimeout(() => (confirmClear = false), 3000);
      return;
    }
    confirmClear = false;
    await ipc.historyClear();
    await load(true);
  }

  async function importBrave() {
    importing = true;
    importMsg = t("import.running");
    try {
      const r = await ipc.importBrave(profile);
      importMsg = [t("import.done", { b: r.bookmarks, h: r.history }), ...r.warnings].join(" · ");
      app.bookmarksVersion++;
      await load(true);
    } catch (e) {
      importMsg = String(e);
    } finally {
      importing = false;
    }
  }
</script>

<div class="lib">
  <header>
    <nav>
      <button class:on={mode === "history"} onclick={() => runAction("history.open")}>
        <Icon name="clock" size={15} />{t("history.open")}
      </button>
      <button class:on={mode === "bookmarks"} onclick={() => runAction("bookmarks.open")}>
        <Icon name="star" size={15} />{t("bookmarks.open")}
      </button>
    </nav>
    <label class="search">
      <Icon name="search" size={14} />
      <input bind:value={q} placeholder={t("library.search")} spellcheck="false" />
    </label>
    {#if mode === "history"}
      <button class="ghost danger" onclick={clearAll}>
        <Icon name="trash" size={14} />{confirmClear ? t("history.clear_confirm") : t("history.clear")}
      </button>
    {/if}
  </header>

  <section class="import">
    {#if profiles.length}
      <Icon name="download" size={15} />
      <span>{t("import.brave")}</span>
      {#if profiles.length > 1}
        <select bind:value={profile} title={t("import.profile")}>
          {#each profiles as [dir, name] (dir)}<option value={dir}>{name}</option>{/each}
        </select>
      {/if}
      <button class="ghost" disabled={importing} onclick={importBrave}>{t("import.brave")}</button>
      {#if importMsg}<span class="msg">{importMsg}</span>{/if}
      <span class="note">{t("import.passwords_note")}</span>
    {:else}
      <span class="note">{t("import.none")}</span>
    {/if}
  </section>

  <div class="list">
    {#if mode === "history"}
      {#each historyGroups as g (g.label)}
        <h3>{g.label}</h3>
        {#each g.items as h (h.id)}
          <div class="row">
            <span class="time">{new Date(h.lastVisit).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" })}</span>
            <button class="link" onmouseup={(e) => open(e, h.url)} title={h.url}>
              <span class="title">{h.title || hostOf(h.url)}</span>
              <span class="host">{hostOf(h.url)}</span>
            </button>
            <button class="icon-btn mini" title={t("library.delete")} onclick={async () => { await ipc.historyDelete(h.id); history = history.filter((x) => x.id !== h.id); }}>
              <Icon name="x" size={13} />
            </button>
          </div>
        {/each}
      {:else}
        <p class="empty">{t("library.empty")}</p>
      {/each}
      {#if hasMore}<button class="ghost more" onclick={() => load(false)}>{t("library.more")}</button>{/if}
    {:else}
      {#each bookmarkGroups as [folder, items] (folder)}
        <h3><Icon name="folder" size={13} /> {folder}</h3>
        {#each items as b (b.id)}
          <div class="row">
            <button class="link" onmouseup={(e) => open(e, b.url)} title={b.url}>
              <span class="title">{b.title || hostOf(b.url)}</span>
              <span class="host">{hostOf(b.url)}</span>
            </button>
            <button class="icon-btn mini" title={t("library.delete")} onclick={async () => { await ipc.bookmarkRemove({ id: b.id }); app.bookmarksVersion++; }}>
              <Icon name="x" size={13} />
            </button>
          </div>
        {/each}
      {:else}
        <p class="empty">{t("library.empty")}</p>
      {/each}
    {/if}
  </div>
</div>

<style>
  .lib {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    padding: 22px 28px 0;
    gap: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  nav {
    display: flex;
    gap: 4px;
    padding: 3px;
    border-radius: var(--k-radius);
    background: var(--k-input);
  }
  nav button,
  .ghost {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 12px;
    border: 0;
    border-radius: calc(var(--k-radius) * 0.8);
    background: transparent;
    color: var(--k-text-dim);
    font: inherit;
  }
  nav button.on {
    background: var(--k-tab-active);
    color: var(--k-text);
  }
  .ghost {
    background: var(--k-input);
  }
  .ghost:hover:not(:disabled),
  nav button:hover {
    color: var(--k-text);
    background: var(--k-hover);
  }
  .ghost.danger:hover {
    color: #ff8a8a;
  }
  .search {
    flex: 1;
    min-width: 200px;
    max-width: 420px;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 12px;
    border-radius: var(--k-radius);
    background: var(--k-input);
    color: var(--k-text-dim);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--k-text);
    font: inherit;
  }
  .import {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    padding: 10px 14px;
    border-radius: var(--k-radius);
    border: 1px solid var(--k-border);
    color: var(--k-text-dim);
  }
  .import select {
    background: var(--k-input);
    color: var(--k-text);
    border: 1px solid var(--k-border);
    border-radius: 6px;
    font: inherit;
    padding: 3px 6px;
  }
  .msg {
    color: var(--k-text);
  }
  .note {
    flex-basis: 100%;
    font-size: 0.85em;
    opacity: 0.8;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 24px;
    scrollbar-width: thin;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 18px 0 6px;
    font-size: 0.82em;
    font-weight: 600;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    color: var(--k-text-dim);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 8px;
    border-radius: var(--k-radius);
  }
  .row:hover {
    background: var(--k-hover);
  }
  .time {
    width: 48px;
    flex: none;
    color: var(--k-text-dim);
    font-variant-numeric: tabular-nums;
    font-size: 0.9em;
  }
  .link {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 10px;
    border: 0;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    text-align: left;
    padding: 0;
  }
  .title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .host {
    color: var(--k-text-dim);
    font-size: 0.88em;
    flex: none;
  }
  .row .icon-btn {
    opacity: 0;
  }
  .row:hover .icon-btn {
    opacity: 1;
  }
  .empty {
    color: var(--k-text-dim);
    text-align: center;
    margin-top: 60px;
  }
  .more {
    margin: 14px auto 0;
  }
</style>
