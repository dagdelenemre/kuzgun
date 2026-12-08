<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../lib/i18n.svelte";
  import { isLikelyUrl } from "../lib/url";
  import type { PaletteItem } from "../lib/types";

  let {
    items,
    query = "",
    search,
    onclose,
  }: {
    items: PaletteItem[];
    query?: string;
    /** Yazılan metin için ek (geçmiş / yer imi) sonuçlar. */
    search?: (q: string) => Promise<PaletteItem[]>;
    onclose: (choice?: PaletteItem) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let q = $state(query);
  let sel = $state(0);
  let remote = $state<PaletteItem[]>([]);
  let searchSeq = 0;

  // Geçmiş/yer imi araması: yazmayı bekleyip tek sorgu at, eski yanıtları yok say.
  $effect(() => {
    const needle = q.trim();
    const seq = ++searchSeq;
    if (!search || needle.length < 2) {
      remote = [];
      return;
    }
    const timer = setTimeout(async () => {
      const r = await search(needle);
      if (seq === searchSeq) remote = r;
    }, 90);
    return () => clearTimeout(timer);
  });
  let input: HTMLInputElement;
  let list: HTMLDivElement;

  onMount(() => {
    input.focus();
    input.select();
  });

  /** Basit bulanık eşleşme: harf sırası korunmalı; ardışık ve kelime başı eşleşmeler daha çok puan alır. */
  function score(text: string, needle: string): number {
    if (!needle) return 1;
    const h = text.toLocaleLowerCase("tr");
    const n = needle.toLocaleLowerCase("tr");
    const direct = h.indexOf(n);
    if (direct >= 0) return 100 - direct + (direct === 0 || /\W/.test(h[direct - 1]) ? 50 : 0);
    let s = 0,
      j = 0,
      streak = 0;
    for (let i = 0; i < h.length && j < n.length; i++) {
      if (h[i] === n[j]) {
        j++;
        streak++;
        s += streak * 2 + (i === 0 || /\W/.test(h[i - 1]) ? 5 : 0);
      } else streak = 0;
    }
    return j === n.length ? s : 0;
  }

  const results = $derived.by(() => {
    const needle = q.trim();
    const scored = items
      .map((it) => ({ it, s: Math.max(score(it.label, needle), score(it.detail ?? "", needle) * 0.6) }))
      .filter((x) => x.s > 0);
    if (needle) scored.sort((a, b) => b.s - a.s);
    const out = scored.slice(0, 60).map((x) => x.it);
    // Açık sekmelerde zaten olan adresleri geçmiş sonuçlarında tekrar gösterme.
    const openUrls = new Set(items.filter((i) => i.kind === "tab").map((i) => i.detail));
    out.push(...remote.filter((r) => !openUrls.has(r.detail)));
    if (needle) {
      const open: PaletteItem = isLikelyUrl(needle)
        ? { id: "open", kind: "open", label: t("palette.open_url", { q: needle }), icon: "globe", action: "open.new", arg: needle }
        : { id: "search", kind: "search", label: t("palette.search", { q: needle }), icon: "search", action: "open.new", arg: needle };
      // URL gibi görünüyorsa veya hiç sonuç yoksa en üste koy.
      if (isLikelyUrl(needle) || out.length === 0) out.unshift(open);
      else out.push(open);
    }
    return out;
  });

  $effect(() => {
    void q;
    sel = 0;
  });

  function move(d: number) {
    if (!results.length) return;
    sel = (sel + d + results.length) % results.length;
    list?.querySelector(`[data-i="${sel}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey) || (e.ctrlKey && e.key === "n")) {
      e.preventDefault();
      move(1);
    } else if (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey) || (e.ctrlKey && e.key === "p")) {
      e.preventDefault();
      move(-1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      const r = results[sel];
      if (r) onclose(r);
    } else if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    }
  }

  const kindLabel = (k: PaletteItem["kind"]) =>
    ({
      tab: t("palette.kind.tab"),
      workspace: t("palette.kind.workspace"),
      action: t("palette.kind.action"),
      history: t("palette.kind.history"),
      bookmark: t("palette.kind.bookmark"),
    })[k as string] ?? "";
</script>

<div class="palette" role="dialog" aria-modal="true">
  <label class="field">
    <Icon name="command" size={16} />
    <input bind:this={input} bind:value={q} placeholder={t("palette.placeholder")} spellcheck="false" onkeydown={onkey} />
  </label>
  <div class="list" bind:this={list}>
    {#each results as r, i (r.id)}
      <button
        class="row"
        class:sel={i === sel}
        data-i={i}
        onmousemove={() => (sel = i)}
        onclick={() => onclose(r)}
      >
        <span class="ic">
          {#if r.favicon}<img src={r.favicon} alt="" />{:else}<Icon name={r.icon ?? (r.kind === "tab" ? "globe" : "command")} size={15} />{/if}
        </span>
        <span class="label">{r.label}</span>
        {#if r.detail}<span class="detail">{r.detail}</span>{/if}
        <span class="right">
          {#if r.keys}<kbd>{r.keys}</kbd>{:else}<span class="kind">{kindLabel(r.kind)}</span>{/if}
        </span>
      </button>
    {:else}
      <div class="empty">{t("palette.empty")}</div>
    {/each}
  </div>
</div>

<style>
  .palette {
    width: min(640px, 92vw);
    max-height: 62vh;
    display: flex;
    flex-direction: column;
    border-radius: calc(var(--k-radius) * 1.4);
    background: var(--k-popup);
    border: 1px solid var(--k-border);
    box-shadow: var(--k-popup-shadow);
    overflow: hidden;
    animation: pop 140ms cubic-bezier(0.2, 0.9, 0.3, 1.2);
  }
  @keyframes pop {
    from {
      transform: translateY(-6px) scale(0.98);
      opacity: 0;
    }
  }
  .field {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 16px;
    height: 52px;
    border-bottom: 1px solid var(--k-border);
    color: var(--k-text-dim);
  }
  .field input {
    flex: 1;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    font-size: 1.1em;
  }
  .list {
    overflow-y: auto;
    padding: 6px;
    scrollbar-width: thin;
  }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 38px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--k-radius);
    background: transparent;
    color: var(--k-text);
    font: inherit;
    text-align: left;
  }
  .row.sel {
    background: color-mix(in srgb, var(--k-accent) 20%, transparent);
  }
  .ic {
    width: 18px;
    display: grid;
    place-items: center;
    color: var(--k-text-dim);
    flex: none;
  }
  .ic img {
    width: 16px;
    height: 16px;
    border-radius: 3px;
  }
  .label {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .detail {
    color: var(--k-text-dim);
    font-size: 0.88em;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    flex: 1;
    min-width: 0;
  }
  .right {
    margin-left: auto;
    flex: none;
    padding-left: 8px;
  }
  kbd,
  .kind {
    font-family: inherit;
    font-size: 0.78em;
    color: var(--k-text-dim);
  }
  kbd {
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--k-hover);
    border: 1px solid var(--k-border);
  }
  .empty {
    padding: 18px;
    text-align: center;
    color: var(--k-text-dim);
  }
</style>
