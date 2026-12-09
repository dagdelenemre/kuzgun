<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { app } from "../lib/store.svelte";
  import { t, language } from "../lib/i18n.svelte";
  import { openInput } from "../lib/actions";
  import { ipc } from "../lib/ipc";
  import { hostOf } from "../lib/url";
  import logo from "../assets/logo.svg";
  import { CHANNEL } from "../lib/version";

  // Yeni sekme sayfası kabuk içinde çizilir: hiçbir web süreci açılmaz, bellek maliyeti sıfıra yakındır.
  let now = $state(new Date());
  let q = $state("");
  let input: HTMLInputElement;

  onMount(() => {
    const id = setInterval(() => (now = new Date()), 1000 * 15);
    input?.focus();
    return () => clearInterval(id);
  });

  const greeting = $derived.by(() => {
    const h = now.getHours();
    if (h < 6) return t("newtab.greeting.night");
    if (h < 12) return t("newtab.greeting.morning");
    if (h < 18) return t("newtab.greeting.day");
    return t("newtab.greeting.evening");
  });
  const time = $derived(now.toLocaleTimeString(language() === "tr" ? "tr-TR" : "en-US", { hour: "2-digit", minute: "2-digit" }));
  const cfg = $derived(app.config!.newtab);

  function submit(e: KeyboardEvent) {
    if (e.key === "Enter" && q.trim()) {
      openInput(q, false);
      q = "";
      ipc.focusContent();
    }
  }
</script>

<div class="newtab">
  <div class="brand">
    <img class="logo" src={logo} alt="Kuzgun" width="72" height="72" draggable="false" />
    {#if CHANNEL}<span class="beta">{CHANNEL}</span>{/if}
  </div>
  {#if cfg.show_clock}
    <div class="clock">{time}</div>
    <div class="greet">{greeting}</div>
  {/if}
  <label class="search">
    <Icon name="search" size={18} />
    <input bind:this={input} bind:value={q} placeholder={t("newtab.search")} spellcheck="false" onkeydown={submit} />
  </label>
  {#if cfg.shortcuts.length}
    <div class="tiles">
      {#each cfg.shortcuts as s (s.url)}
        <button class="tile" onclick={() => openInput(s.url, false)}>
          <span class="letter">{(s.name || hostOf(s.url)).slice(0, 1).toUpperCase()}</span>
          <span class="name">{s.name || hostOf(s.url)}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .newtab {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 24px;
    padding-bottom: 12vh;
  }
  .brand {
    position: relative;
    display: flex;
    justify-content: center;
  }
  .beta {
    position: absolute;
    right: -30px;
    bottom: -2px;
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--k-accent);
    color: #fff;
    font-size: 0.68em;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .logo {
    width: 72px;
    height: 72px;
    margin-bottom: -6px;
    filter: drop-shadow(0 8px 24px rgba(91, 92, 240, 0.35));
    user-select: none;
  }
  .clock {
    font-size: 64px;
    font-weight: 200;
    letter-spacing: -0.02em;
    color: var(--k-text);
    font-variant-numeric: tabular-nums;
  }
  .greet {
    color: var(--k-text-dim);
    margin-top: -10px;
    margin-bottom: 14px;
  }
  .search {
    width: min(620px, 90%);
    display: flex;
    align-items: center;
    gap: 12px;
    height: 48px;
    padding: 0 18px;
    border-radius: calc(var(--k-radius) * 1.6);
    background: var(--k-input);
    border: 1px solid var(--k-border);
    color: var(--k-text-dim);
    box-shadow: var(--k-float-shadow);
  }
  .search:focus-within {
    border-color: color-mix(in srgb, var(--k-accent) 60%, transparent);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    font-size: 1.15em;
  }
  .tiles {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 18px;
    max-width: 720px;
  }
  .tile {
    width: 92px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 12px 6px;
    border: 0;
    border-radius: var(--k-radius);
    background: transparent;
    color: var(--k-text-dim);
    font: inherit;
    transition: background var(--k-anim), transform var(--k-anim);
  }
  .tile:hover {
    background: var(--k-hover);
    color: var(--k-text);
    transform: translateY(-2px);
  }
  .letter {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    font-weight: 600;
    font-size: 18px;
    background: color-mix(in srgb, var(--k-accent) 22%, var(--k-surface));
    color: var(--k-text);
  }
  .name {
    font-size: 0.85em;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
