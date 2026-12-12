<script lang="ts">
  // Görsel ayarlar (kuzgun:settings). Her değişiklik config.toml'a yazılır ve anında uygulanır.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import Extensions from "./Extensions.svelte";
  import Modules from "./Modules.svelte";
  import { app } from "../lib/store.svelte";
  import { ipc } from "../lib/ipc";
  import { t } from "../lib/i18n.svelte";
  import { isLinux } from "../lib/platform";
  import { allActions, themeNames } from "../lib/actions";
  import { comboFromEvent, normalizeCombo } from "../lib/keys";
  import logo from "../assets/logo.svg";
  import { updates, updateErrorText } from "../lib/update.svelte";
  import { defaultBrowser } from "../lib/defaultbrowser.svelte";
  import { CHANNEL } from "../lib/version";

  const SECTIONS = ["appearance", "layout", "general", "performance", "network", "privacy", "extensions", "plugins", "keys"] as const;
  type Section = (typeof SECTIONS)[number];
  let section = $state<Section>("appearance");

  const ACCENTS = ["#7c8cff", "#ff6b9d", "#5ad1a0", "#ffb35c", "#b38cff", "#5cc8ff", "#39ff88", "#ff5c5c"];
  const ENGINES = [
    ["DuckDuckGo", "https://duckduckgo.com/?q={}"],
    ["Brave Search", "https://search.brave.com/search?q={}"],
    ["Startpage", "https://www.startpage.com/do/search?q={}"],
    ["Google", "https://www.google.com/search?q={}"],
    ["Bing", "https://www.bing.com/search?q={}"],
  ];

  let themes = $state<string[]>([]);
  onMount(async () => (themes = await themeNames()));
  onMount(() => void defaultBrowser.refresh());

  const cfg = $derived(app.config!);

  // Aynı ayara art arda gelen yazmaları birleştir (kaydırıcılar).
  const timers = new Map<string, number>();
  function set(path: string, value: unknown, delay = 0) {
    clearTimeout(timers.get(path));
    if (!delay) return void ipc.setConfigValue(path, value);
    timers.set(path, window.setTimeout(() => ipc.setConfigValue(path, value), delay));
  }

  // ── Kısayollar ──
  let capturing = $state<string | null>(null);
  const bindings = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const [combo, action] of Object.entries(cfg.keybindings)) {
      if (!action) continue;
      m.set(action, [...(m.get(action) ?? []), normalizeCombo(combo)]);
    }
    return m;
  });
  const actionsList = $derived(
    allActions()
      .filter((a) => !a.hidden || bindings.has(a.id))
      .map((a) => ({ id: a.id, label: a.label(), keys: bindings.get(a.id) ?? [] }))
      .sort((a, b) => a.label.localeCompare(b.label, "tr")),
  );
  let keyFilter = $state("");

  function startCapture(action: string) {
    capturing = action;
    const handler = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.key === "Escape") return stop();
      if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return; // değiştiriciyi beklet
      const combo = comboFromEvent(e);
      if (!combo) return;
      const old = bindings.get(action)?.[0];
      ipc.configSetKeybinding(combo, action, old);
      stop();
    };
    const stop = () => {
      capturing = null;
      window.removeEventListener("keydown", handler, true);
    };
    window.addEventListener("keydown", handler, true);
  }

  const kbd = (c: string) => c.split("+").map((p) => (p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1))).join(" + ");
</script>

{#snippet toggle(path: string, value: boolean, label: string, hint?: string)}
  <label class="row">
    <span class="lbl">{label}{#if hint}<small>{hint}</small>{/if}</span>
    <input type="checkbox" class="switch" checked={value} onchange={(e) => set(path, (e.target as HTMLInputElement).checked)} />
  </label>
{/snippet}

{#snippet choice(path: string, value: string, label: string, options: [string, string][])}
  <div class="row">
    <span class="lbl">{label}</span>
    <div class="seg">
      {#each options as [v, l] (v)}
        <button class:on={value === v} onclick={() => set(path, v)}>{l}</button>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet range(path: string, value: number, label: string, min: number, max: number, unit = "px")}
  <label class="row">
    <span class="lbl">{label}</span>
    <span class="rng">
      <input type="range" {min} {max} {value} oninput={(e) => set(path, Number((e.target as HTMLInputElement).value), 180)} />
      <span class="val">{value}{unit}</span>
    </span>
  </label>
{/snippet}

{#snippet text(path: string, value: string, label: string, placeholder = "")}
  <label class="row">
    <span class="lbl">{label}</span>
    <input class="txt" {value} {placeholder} spellcheck="false" onchange={(e) => set(path, (e.target as HTMLInputElement).value)} />
  </label>
{/snippet}

<div class="settings">
  <nav>
    <h2><img src={logo} alt="" width="26" height="26" /> {t("settings.title")}{#if CHANNEL}<span class="beta">{CHANNEL}</span>{/if}</h2>
    {#each SECTIONS as s (s)}
      <button class:on={section === s} onclick={() => (section = s)}>{t(`settings.s.${s}`)}</button>
    {/each}
    <span class="fill"></span>
    <button class="file" onclick={() => ipc.openConfigFile()}><Icon name="code" size={13} /> config.toml</button>
    <button class="file" onclick={() => ipc.openDataDir()}><Icon name="folder" size={13} /> {t("settings.data_dir")}</button>
    <button class="file" title={t("settings.log_hint")} onclick={() => ipc.openLogDir()}><Icon name="script" size={13} /> {t("settings.log")}</button>
  </nav>

  <main>
    {#if section === "appearance"}
      <h3>{t("settings.s.appearance")}</h3>
      <div class="row">
        <span class="lbl">{t("settings.theme")}</span>
        <div class="themes">
          {#each themes as th (th)}
            <button class="theme" class:on={cfg.appearance.theme === th} onclick={() => set("appearance.theme", th)}>{th}</button>
          {/each}
        </div>
      </div>
      <div class="row">
        <span class="lbl">{t("settings.accent")}</span>
        <div class="swatches">
          {#each ACCENTS as c (c)}
            <button class="sw" class:on={cfg.appearance.accent.toLowerCase() === c} style:background={c} aria-label={c} onclick={() => set("appearance.accent", c)}></button>
          {/each}
          <input type="color" value={cfg.appearance.accent} oninput={(e) => set("appearance.accent", (e.target as HTMLInputElement).value, 150)} />
        </div>
      </div>
      {#if !isLinux}
        {@render choice("appearance.backdrop", cfg.appearance.backdrop, t("settings.backdrop"), [["mica", "Mica"], ["acrylic", "Acrylic"], ["tabbed", "Tabbed"], ["none", t("settings.none")]])}
      {/if}
      {@render range("appearance.radius", cfg.appearance.radius, t("settings.radius"), 0, 24)}
      {@render range("appearance.content_radius", cfg.appearance.content_radius, t("settings.content_radius"), 0, 24)}
      {@render range("appearance.font_size", cfg.appearance.font_size, t("settings.font_size"), 11, 18)}
      {@render text("appearance.font_family", cfg.appearance.font_family, t("settings.font"))}
      {@render choice("appearance.density", cfg.appearance.density, t("settings.density"), [["comfortable", t("settings.comfortable")], ["compact", t("settings.compact")]])}
      {@render toggle("appearance.animations", cfg.appearance.animations, t("settings.animations"))}
      <div class="row col">
        <span class="lbl">{t("settings.custom_css")}<small>{t("settings.custom_css_hint")}</small></span>
        <textarea class="txt area" rows="6" spellcheck="false" value={cfg.appearance.custom_css}
          onchange={(e) => set("appearance.custom_css", (e.target as HTMLTextAreaElement).value)}></textarea>
      </div>
    {:else if section === "layout"}
      <h3>{t("settings.s.layout")}</h3>
      {@render choice("layout.tabs", cfg.layout.tabs, t("settings.tabs"), [["vertical", t("settings.vertical")], ["horizontal", t("settings.horizontal")]])}
      {@render choice("layout.sidebar_position", cfg.layout.sidebar_position, t("settings.sidebar_side"), [["left", t("settings.left")], ["right", t("settings.right")]])}
      {@render range("layout.sidebar_width", cfg.layout.sidebar_width, t("settings.sidebar_width"), 180, 480)}
      {@render range("layout.content_margin", cfg.layout.content_margin, t("settings.content_margin"), 0, 24)}
      {@render toggle("layout.show_nav_buttons", cfg.layout.show_nav_buttons, t("settings.nav_buttons"))}
      {@render toggle("layout.show_address_bar", cfg.layout.show_address_bar, t("settings.address_bar"))}
    {:else if section === "general"}
      <h3>{t("settings.s.general")}</h3>
      {@render choice("general.language", cfg.general.language, t("settings.language"), [["tr", "Türkçe"], ["en", "English"]])}
      <div class="row">
        <span class="lbl">{t("settings.search_engine")}</span>
        <select class="txt" value={cfg.general.search_engine} onchange={(e) => set("general.search_engine", (e.target as HTMLSelectElement).value)}>
          {#each ENGINES as [name, url] (url)}<option value={url}>{name}</option>{/each}
          {#if !ENGINES.some(([, u]) => u === cfg.general.search_engine)}<option value={cfg.general.search_engine}>{cfg.general.search_engine}</option>{/if}
        </select>
      </div>
      {@render text("general.homepage", cfg.general.homepage, t("settings.homepage"), "kuzgun:newtab")}
      <div class="row">
        <span class="lbl">
          {t("db.title")}
          <small>
            {#if defaultBrowser.status === null}…
            {:else if defaultBrowser.status.is_default}{t("db.is_default")}
            {:else if defaultBrowser.waiting}{t("db.waiting")}
            {:else}{t("db.not_default")}{/if}
          </small>
        </span>
        {#if defaultBrowser.status && !defaultBrowser.status.is_default}
          <button class="mini primary" onclick={() => defaultBrowser.make()}>{t("db.make")}</button>
        {/if}
      </div>
      {@render toggle("general.ask_default_browser", cfg.general.ask_default_browser, t("db.ask_toggle"))}
      {@render toggle("general.restore_session", cfg.general.restore_session, t("settings.restore"))}
      {@render toggle("general.save_passwords", cfg.general.save_passwords, t("settings.passwords"))}
      {@render toggle("general.autofill", cfg.general.autofill, t("settings.autofill"))}
      {@render toggle("newtab.show_clock", cfg.newtab.show_clock, t("settings.clock"))}
      <h3 class="sub">{t("update.title")}</h3>
      <div class="row">
        <span class="lbl">
          {t("update.status")}
          <small>
            {#if updates.state === "checking"}{t("update.checking")}
            {:else if updates.state === "none"}{t("update.none", { v: updates.current })}
            {:else if updates.state === "available"}{t("update.available", { v: updates.version })}
            {:else if updates.state === "installing"}{t("update.installing", { p: Math.round(updates.progress * 100) })}
            {:else if updates.state === "error"}{updateErrorText(updates.error)}
            {:else}{t("update.idle")}{/if}
          </small>
        </span>
        <span class="btns">
          {#if updates.state === "available"}
            <button class="mini primary" onclick={() => updates.install()}>{t("update.install")}</button>
          {/if}
          <button class="mini" disabled={updates.state === "checking" || updates.state === "installing"} onclick={() => updates.check()}>{t("update.check")}</button>
        </span>
      </div>
      {#if updates.state === "available" && updates.notes}<pre class="notes">{updates.notes}</pre>{/if}
      {@render toggle("updates.auto_check", cfg.updates.auto_check, t("update.auto"), t("update.auto_hint"))}
      {@render text("updates.endpoint", cfg.updates.endpoint, t("update.endpoint"), "https://…/latest.json")}
    {:else if section === "performance"}
      <h3>{t("settings.s.performance")}</h3>
      {@render choice("performance.suspend_after_secs", String(cfg.performance.suspend_after_secs), t("settings.suspend"), [["0", t("settings.off")], ["60", "1 dk"], ["300", "5 dk"], ["900", "15 dk"], ["1800", "30 dk"]])}
      {@render choice("performance.discard_after_secs", String(cfg.performance.discard_after_secs), t("settings.discard"), [["0", t("settings.off")], ["900", "15 dk"], ["1800", "30 dk"], ["3600", "1 sa"], ["7200", "2 sa"]])}
      {@render toggle("performance.low_memory_background", cfg.performance.low_memory_background, t("settings.low_mem"))}
      {@render toggle("performance.keep_audible_awake", cfg.performance.keep_audible_awake, t("settings.audible"))}
    {:else if section === "network"}
      <h3>{t("settings.s.network")}</h3>
      {@render choice("network.default_mode", cfg.network.default_mode, t("settings.default_mode"), [["direct", t("net.mode.direct")], ["antidpi", "Anti-DPI"], ["tor", "Tor"], ["wireguard", "WireGuard"], ["proxy", "Proxy"]])}
      {@render toggle("network.fast_direct", cfg.network.fast_direct, t("settings.fast_direct"), t("settings.fast_direct_hint"))}
      {@render toggle("network.doh", cfg.network.doh, t("settings.doh"), t("settings.doh_hint"))}
      <div class="row col">
        <span class="lbl">{t("settings.doh_servers")}</span>
        <textarea class="txt area" rows="3" spellcheck="false" value={cfg.network.doh_servers.join("\n")}
          onchange={(e) => set("network.doh_servers", (e.target as HTMLTextAreaElement).value.split("\n").map((s) => s.trim()).filter(Boolean))}></textarea>
      </div>
      {@render choice("network.antidpi_method", cfg.network.antidpi_method, t("settings.antidpi"), [["tlsrec+split", "tlsrec + split"], ["tlsrec", "tlsrec"], ["split", "split"]])}
      {@render text("network.upstream_proxy", cfg.network.upstream_proxy, t("settings.upstream"), "http://127.0.0.1:8080")}
      {@render text("network.wireguard_config", cfg.network.wireguard_config, t("settings.wg_conf"), "C:\\...\\wg0.conf")}
    {:else if section === "privacy"}
      <h3>{t("settings.s.privacy")}</h3>
      {@render toggle("privacy.adblock", cfg.privacy.adblock, t("settings.adblock"))}
      {@render choice("privacy.tracking_prevention", cfg.privacy.tracking_prevention, t("settings.tracking"), [["none", t("settings.off")], ["basic", t("settings.basic")], ["balanced", t("settings.balanced")], ["strict", t("settings.strict")]])}
      {@render toggle("privacy.fingerprint_noise", cfg.privacy.fingerprint_noise, t("settings.fingerprint"), t("settings.new_tabs_only"))}
      {@render toggle("privacy.block_webrtc_leak", cfg.privacy.block_webrtc_leak, t("settings.webrtc"), t("settings.restart_needed"))}
      {@render toggle("privacy.encrypt_data", cfg.privacy.encrypt_data, t("settings.encrypt"), t("settings.restart_needed"))}
      <label class="row">
        <span class="lbl">{t("settings.history_days")}<small>{t("settings.history_days_hint")}</small></span>
        <input class="txt num" type="number" min="0" max="3650" value={cfg.privacy.history_days}
          onchange={(e) => set("privacy.history_days", Math.max(0, Number((e.target as HTMLInputElement).value) | 0))} />
      </label>
      <div class="row col">
        <span class="lbl">{t("settings.allowlist")}</span>
        <textarea class="txt area" rows="3" spellcheck="false" value={cfg.privacy.adblock_allowlist.join("\n")}
          onchange={(e) => set("privacy.adblock_allowlist", (e.target as HTMLTextAreaElement).value.split("\n").map((s) => s.trim()).filter(Boolean))}></textarea>
      </div>
    {:else if section === "extensions"}
      <Extensions />
    {:else if section === "plugins"}
      <Modules />
    {:else}
      <h3>{t("settings.s.keys")}</h3>
      <input class="txt" style="width:100%;margin-bottom:10px" placeholder={t("library.search")} bind:value={keyFilter} spellcheck="false" />
      {#each actionsList.filter((a) => !keyFilter || a.label.toLowerCase().includes(keyFilter.toLowerCase()) || a.keys.some((k) => k.includes(keyFilter.toLowerCase()))) as a (a.id)}
        <div class="row key">
          <span class="lbl">{a.label}<small>{a.id}</small></span>
          <span class="keys">
            {#if capturing === a.id}
              <span class="capture">{t("settings.press_keys")}</span>
            {:else}
              {#each a.keys as k (k)}<kbd>{kbd(k)}</kbd>{/each}
            {/if}
            <button class="mini" onclick={() => startCapture(a.id)}>{t("settings.change")}</button>
            {#if a.keys.length}<button class="mini" onclick={() => ipc.configSetKeybinding(a.keys[0], "")}>{t("settings.unbind")}</button>{/if}
          </span>
        </div>
      {/each}
    {/if}
  </main>
</div>

<style>
  .settings {
    position: absolute;
    inset: 0;
    display: flex;
  }
  nav {
    width: 210px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 22px 12px;
    border-right: 1px solid var(--k-border);
  }
  nav h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 10px 14px;
    font-size: 1.2em;
    font-weight: 600;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--k-radius);
    background: transparent;
    color: var(--k-text-dim);
    text-align: left;
  }
  nav button:hover {
    background: var(--k-hover);
    color: var(--k-text);
  }
  nav button.on {
    background: var(--k-tab-active);
    color: var(--k-text);
  }
  nav .fill {
    flex: 1;
  }
  nav .file {
    font-size: 0.9em;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 22px 32px 40px;
    scrollbar-width: thin;
  }
  main :global(h3) {
    margin: 0 0 14px;
    font-size: 1.05em;
    font-weight: 600;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 46px;
    padding: 6px 0;
    border-bottom: 1px solid color-mix(in srgb, var(--k-border) 60%, transparent);
  }
  .row.col {
    flex-direction: column;
    align-items: stretch;
  }
  .lbl {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .lbl small {
    color: var(--k-text-dim);
    font-size: 0.82em;
  }
  .txt {
    height: 32px;
    min-width: 260px;
    padding: 0 10px;
    border: 1px solid var(--k-border);
    border-radius: 7px;
    background: var(--k-input);
    color: var(--k-text);
    font: inherit;
  }
  .txt.area {
    height: auto;
    padding: 8px 10px;
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 0.9em;
    resize: vertical;
  }
  h2 .beta {
    margin-left: 6px;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--k-accent);
    color: #fff;
    font-size: 0.55em;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    vertical-align: middle;
  }
  h3.sub {
    margin-top: 26px;
  }
  .btns {
    display: flex;
    gap: 6px;
  }
  .mini.primary {
    background: var(--k-accent);
    color: #fff;
  }
  .notes {
    margin: 6px 0;
    padding: 8px 10px;
    border-radius: 7px;
    background: var(--k-input);
    white-space: pre-wrap;
    font-size: 0.85em;
    max-height: 160px;
    overflow: auto;
  }
  .txt.num {
    min-width: 0;
    width: 100px;
  }
  .seg {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 9px;
    background: var(--k-input);
    flex-wrap: wrap;
  }
  .seg button {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--k-text-dim);
  }
  .seg button.on {
    background: var(--k-tab-active);
    color: var(--k-text);
    box-shadow: var(--k-tab-active-shadow);
  }
  .rng {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .rng input {
    width: 200px;
    accent-color: var(--k-accent);
  }
  .val {
    width: 48px;
    text-align: right;
    color: var(--k-text-dim);
    font-variant-numeric: tabular-nums;
  }
  .switch {
    width: 38px;
    height: 22px;
    accent-color: var(--k-accent);
  }
  .themes,
  .swatches {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .theme {
    height: 30px;
    padding: 0 14px;
    border: 1px solid var(--k-border);
    border-radius: 8px;
    background: var(--k-input);
    color: var(--k-text);
  }
  .theme.on {
    border-color: var(--k-accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--k-accent) 35%, transparent);
  }
  .sw {
    width: 26px;
    height: 26px;
    border: 2px solid transparent;
    border-radius: 50%;
  }
  .sw.on {
    border-color: var(--k-text);
  }
  input[type="color"] {
    width: 30px;
    height: 28px;
    padding: 0;
    border: 0;
    background: transparent;
  }
  .keys {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  kbd {
    padding: 2px 7px;
    border: 1px solid var(--k-border);
    border-radius: 5px;
    background: var(--k-hover);
    font-family: inherit;
    font-size: 0.85em;
  }
  .capture {
    color: var(--k-accent);
    font-size: 0.9em;
  }
  .mini {
    height: 26px;
    padding: 0 9px;
    border: 1px solid var(--k-border);
    border-radius: 6px;
    background: transparent;
    color: var(--k-text-dim);
    font-size: 0.85em;
  }
  .mini:hover {
    color: var(--k-text);
    background: var(--k-hover);
  }
</style>
