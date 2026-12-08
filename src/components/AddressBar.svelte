<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/store.svelte";
  import { t } from "../lib/i18n.svelte";
  import { displayUrl, hostOf, isInternal } from "../lib/url";
  import { openInput, runAction } from "../lib/actions";
  import { freeze } from "../lib/freeze.svelte";
  import { ipc } from "../lib/ipc";
  import type { Suggestion } from "../lib/types";

  let input: HTMLInputElement;
  let value = $state("");
  let editing = $state(false);
  let typed = $state(false); // kullanıcı bu odakta bir şey yazdı mı
  let suggestions = $state<Suggestion[]>([]);
  let sel = $state(-1);
  let bookmarked = $state(false);
  let holding = false;
  let seq = 0;

  const tab = $derived(app.activeTab);
  const secure = $derived(tab?.url.startsWith("https://") ?? false);
  const web = $derived(!!tab && !isInternal(tab.url));
  const open = $derived(editing && typed && suggestions.length > 0);
  const allowlisted = $derived.by(() => {
    const url = tab?.url;
    if (!url || !web) return false;
    let host = "";
    try {
      host = new URL(url).hostname.replace(/^www\./, "");
    } catch {
      return false;
    }
    return (app.config?.privacy.adblock_allowlist ?? []).some((a) => host === a || host.endsWith("." + a));
  });

  // Düzenleme yapılmıyorsa adres çubuğu aktif sekmenin URL'sini izler.
  $effect(() => {
    if (!editing) value = displayUrl(tab?.url ?? "");
  });

  // Ctrl+L vb. ile odak isteği.
  $effect(() => {
    if (app.focusAddress > 0) {
      input?.focus();
      input?.select();
    }
  });

  // Yıldız: aktif adres yer imlerinde mi?
  $effect(() => {
    const url = tab?.url;
    void app.bookmarksVersion;
    if (!url || isInternal(url)) {
      bookmarked = false;
      return;
    }
    ipc.bookmarkIs(url).then((b) => {
      if (tab?.url === url) bookmarked = b;
    });
  });

  // Öneriler görünürken içerik sayfasını dondur ki liste sayfanın üstüne taşabilsin.
  $effect(() => {
    if (open && !holding) {
      holding = true;
      freeze.hold();
    } else if (!open && holding) {
      holding = false;
      freeze.release();
    }
  });

  function onInput() {
    typed = true;
    sel = -1;
    const q = value.trim();
    const my = ++seq;
    if (!q) {
      suggestions = [];
      return;
    }
    setTimeout(async () => {
      if (my !== seq) return;
      const rows = await ipc.suggest(q, 8).catch(() => []);
      if (my === seq) suggestions = rows;
    }, 60);
  }

  function finish() {
    editing = false;
    typed = false;
    suggestions = [];
    sel = -1;
    input.blur();
  }

  function go(text: string, newTab: boolean) {
    finish();
    openInput(text, newTab || !tab);
    ipc.focusContent();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" && open) {
      e.preventDefault();
      sel = (sel + 1) % suggestions.length;
    } else if (e.key === "ArrowUp" && open) {
      e.preventDefault();
      sel = sel <= 0 ? suggestions.length - 1 : sel - 1;
    } else if (e.key === "Enter") {
      const pick = sel >= 0 ? suggestions[sel]?.url : value.trim();
      if (pick) go(pick, e.altKey);
    } else if (e.key === "Escape") {
      value = displayUrl(tab?.url ?? "");
      finish();
      ipc.focusContent();
    }
  }
</script>

<div class="wrap">
  <label class="address" class:focused={editing}>
    <span class="lead">
      {#if web}
        <Icon name={secure ? "lock" : "globe"} size={13} />
      {:else}
        <Icon name="search" size={13} />
      {/if}
    </span>
    <input
      bind:this={input}
      bind:value
      spellcheck="false"
      autocomplete="off"
      placeholder={t("address.placeholder")}
      onfocus={() => {
        editing = true;
        typed = false;
        requestAnimationFrame(() => input.select());
      }}
      onblur={() => {
        // Öneriye tıklama blur'dan önce işlensin diye kısa gecikme.
        setTimeout(() => {
          if (document.activeElement !== input) {
            editing = false;
            typed = false;
            suggestions = [];
          }
        }, 120);
      }}
      oninput={onInput}
      onkeydown={onKey}
    />
    {#if web && !editing && app.config?.privacy.adblock}
      {@const off = allowlisted}
      <button
        class="shield"
        class:off
        title={off ? t("adblock.off_here") : t("adblock.blocked", { n: tab?.blocked ?? 0 })}
        onclick={(e) => {
          e.preventDefault();
          runAction("adblock.toggle_site");
        }}
      >
        <Icon name="shield" size={13} />
        {#if !off && (tab?.blocked ?? 0) > 0}<span>{tab!.blocked > 999 ? "999+" : tab!.blocked}</span>{/if}
      </button>
    {/if}
    {#if web && !editing}
      <button
        class="icon-btn mini star"
        class:on={bookmarked}
        title={t(bookmarked ? "bookmark.remove" : "bookmark.add")}
        onclick={(e) => {
          e.preventDefault();
          runAction("bookmark.toggle");
        }}
      >
        <Icon name="star" size={14} filled={bookmarked} />
      </button>
    {/if}
  </label>

  {#if open}
    <div class="dropdown" role="listbox">
      {#each suggestions as s, i (s.url)}
        <button
          class="sug"
          class:sel={i === sel}
          role="option"
          aria-selected={i === sel}
          onmousedown={(e) => e.preventDefault()}
          onmousemove={() => (sel = i)}
          onclick={(e) => go(s.url, e.ctrlKey)}
        >
          <Icon name={s.kind === "bookmark" ? "star" : "clock"} size={14} />
          <span class="title">{s.title || hostOf(s.url)}</span>
          <span class="url">{s.url}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
  }
  .address {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--k-control-height);
    padding: 0 6px 0 10px;
    border-radius: var(--k-radius);
    background: var(--k-input);
    border: 1px solid transparent;
    color: var(--k-text-dim);
    transition: background var(--k-anim), border-color var(--k-anim), box-shadow var(--k-anim);
  }
  .address:hover {
    background: var(--k-input-hover);
  }
  .address.focused {
    background: var(--k-input-focus);
    border-color: color-mix(in srgb, var(--k-accent) 60%, transparent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--k-accent) 18%, transparent);
    color: var(--k-text);
  }
  .lead {
    display: grid;
    place-items: center;
    flex: none;
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--k-text);
    font: inherit;
  }
  input::placeholder {
    color: var(--k-text-dim);
  }
  .shield {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    padding: 0 6px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: #5ad1a0;
    font-size: 0.8em;
    font-variant-numeric: tabular-nums;
    flex: none;
  }
  .shield:hover {
    background: var(--k-hover);
  }
  .shield.off {
    color: var(--k-text-dim);
    opacity: 0.6;
  }
  .star.on {
    color: var(--k-accent);
  }
  .dropdown {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    width: max(100%, 560px);
    z-index: 900;
    padding: 6px;
    border-radius: calc(var(--k-radius) * 1.2);
    background: var(--k-popup);
    border: 1px solid var(--k-border);
    box-shadow: var(--k-popup-shadow);
  }
  .sug {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--k-radius);
    background: transparent;
    color: var(--k-text-dim);
    font: inherit;
    text-align: left;
  }
  .sug.sel {
    background: color-mix(in srgb, var(--k-accent) 20%, transparent);
  }
  .title {
    color: var(--k-text);
    flex: none;
    max-width: 55%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .url {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 0.88em;
  }
</style>
