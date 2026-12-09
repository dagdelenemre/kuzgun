<script lang="ts">
  // Kali sayfası (kuzgun:kali): WSL2 üzerindeki Kali'ye gömülü terminal + araç menüsü.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { ipc } from "../lib/ipc";
  import { t } from "../lib/i18n.svelte";
  import { terms, kaliCtx, type TermKind } from "../lib/term.svelte";
  import { TOOL_GROUPS, PACKAGES, packageCmd, parseTarget, fill } from "../lib/kali";

  type Status = { wsl: boolean; installed: boolean; distros: string[] } | null;
  let status = $state<Status>(null);
  let box = $state<HTMLDivElement>();
  let menu = $state(false);
  let hint = $state("");

  async function refresh() {
    status = await ipc.kaliStatus().catch(() => ({ wsl: false, installed: false, distros: [] }));
  }

  onMount(() => {
    void refresh();
    terms.onExit = (info) => {
      if (info.kind === "kali-install") void refresh();
    };
    // İlk açılışta Kali kuruluysa hazır bir terminal olsun.
    return () => (terms.onExit = null);
  });

  $effect(() => {
    if (status?.installed && terms.list.length === 0) void terms.open("kali");
  });

  // Aktif terminali kutuya yerleştir.
  $effect(() => {
    const id = terms.active;
    if (box && id != null) terms.attach(id, box);
  });

  onMount(() => {
    const ro = new ResizeObserver(() => terms.fit(terms.active));
    if (box) ro.observe(box);
    return () => ro.disconnect();
  });

  const target = $derived(parseTarget(kaliCtx.target));
  const activeInfo = $derived(terms.list.find((x) => x.id === terms.active));

  async function kaliTerminal(): Promise<number | null> {
    if (activeInfo && !activeInfo.exited && (activeInfo.kind === "kali" || activeInfo.kind === "kali-root")) return activeInfo.id;
    const live = terms.list.find((x) => !x.exited && (x.kind === "kali" || x.kind === "kali-root"));
    if (live) {
      terms.active = live.id;
      return live.id;
    }
    if (!status?.installed) {
      flash(t("kali.need_install"));
      return null;
    }
    return terms.open("kali");
  }

  function flash(text: string) {
    hint = text;
    setTimeout(() => (hint = ""), 3500);
  }

  async function runTemplate(cmd: string) {
    const filled = fill(cmd, target);
    if (filled == null) return flash(t("kali.need_target"));
    const id = await kaliTerminal();
    if (id != null) terms.type(id, filled);
  }

  async function openKind(kind: TermKind) {
    menu = false;
    await terms.open(kind);
  }
</script>

<div class="kali">
  <aside>
    <header>
      <span class="mark"><Icon name="terminal" size={18} /></span>
      <div>
        <h2>Kali</h2>
        <small>
          {#if status === null}{t("kali.checking")}
          {:else if status.installed}<span class="ok">● {t("kali.ready")}</span>
          {:else if status.wsl}<span class="warn">● {t("kali.not_installed")}</span>
          {:else}<span class="warn">● {t("kali.no_wsl")}</span>{/if}
        </small>
      </div>
    </header>

    {#if status && !status.installed}
      <div class="card">
        <p>{status.wsl ? t("kali.install_text") : t("kali.install_text_wsl")}</p>
        <button class="primary" onclick={() => openKind("kali-install")}>{t("kali.install")}</button>
        <small>{t("kali.install_note")}</small>
      </div>
    {/if}

    <label class="target">
      <span>{t("kali.target")}</span>
      <input bind:value={kaliCtx.target} placeholder="example.com" spellcheck="false" />
    </label>

    {#each TOOL_GROUPS as g (g.id)}
      <section>
        <h3>{t(`kali.g.${g.id}`)}</h3>
        <div class="chips">
          {#each g.tools as tool (tool.name)}
            <button class="chip" class:gui={tool.gui} title={fill(tool.cmd, target) ?? tool.cmd} onclick={() => runTemplate(tool.cmd)}>{tool.name}</button>
          {/each}
        </div>
      </section>
    {/each}

    <section>
      <h3>{t("kali.g.packages")}</h3>
      <div class="chips">
        {#each PACKAGES as p (p.pkg)}
          <button class="chip pkg" title={packageCmd(p.pkg)} onclick={() => runTemplate(packageCmd(p.pkg))}>{t(`kali.pkg.${p.name}`)}</button>
        {/each}
      </div>
    </section>

    <p class="tips">{t("kali.tips")}</p>
  </aside>

  <main>
    <div class="bar">
      {#each terms.list as s (s.id)}
        <div class="ttab" class:on={terms.active === s.id} class:dead={s.exited}>
          <button class="tname" onclick={() => (terms.active = s.id)}>{s.title}</button>
          <button class="tx" aria-label={t("tab.close")} onclick={() => terms.close(s.id)}><Icon name="x" size={12} /></button>
        </div>
      {/each}
      <div class="newwrap">
        <button class="tnew" aria-label={t("kali.new_terminal")} title={t("kali.new_terminal")} onclick={() => (menu = !menu)}><Icon name="plus" size={14} /></button>
        {#if menu}
          <div class="menu">
            <button disabled={!status?.installed} onclick={() => openKind("kali")}>Kali</button>
            <button disabled={!status?.installed} onclick={() => openKind("kali-root")}>Kali (root)</button>
            <button onclick={() => openKind("powershell")}>PowerShell</button>
            <button onclick={() => openKind("cmd")}>cmd</button>
          </div>
        {/if}
      </div>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
    <div class="screen" bind:this={box}></div>
    {#if terms.list.length === 0}
      <div class="empty">{t("kali.empty")}</div>
    {/if}
  </main>
</div>

<style>
  .kali {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-columns: 290px 1fr;
    background: var(--k-content-bg);
    color: var(--k-text);
    overflow: hidden;
  }
  aside {
    overflow-y: auto;
    padding: 16px 14px;
    border-right: 1px solid var(--k-border);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .mark {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--k-accent) 22%, transparent);
    color: var(--k-accent);
  }
  h2 {
    margin: 0;
    font-size: 1.05em;
  }
  header small {
    color: var(--k-text-dim);
    font-size: 0.8em;
  }
  .ok {
    color: #5ad1a0;
  }
  .warn {
    color: #ffb35c;
  }
  .card {
    padding: 12px;
    border-radius: 10px;
    border: 1px solid var(--k-border);
    background: var(--k-input);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .card p {
    margin: 0;
    font-size: 0.88em;
    line-height: 1.45;
  }
  .card small,
  .tips {
    color: var(--k-text-dim);
    font-size: 0.78em;
    line-height: 1.45;
    margin: 0;
  }
  .primary {
    height: 32px;
    border: 0;
    border-radius: 8px;
    background: var(--k-accent);
    color: #fff;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .target {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 0.8em;
    color: var(--k-text-dim);
  }
  .target input {
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--k-border);
    border-radius: 7px;
    background: var(--k-input);
    color: var(--k-text);
    font: 0.95rem "Cascadia Mono", Consolas, monospace;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 0.74em;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--k-text-dim);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .chip {
    height: 26px;
    padding: 0 9px;
    border: 1px solid var(--k-border);
    border-radius: 6px;
    background: transparent;
    color: var(--k-text);
    font: 0.82em "Cascadia Mono", Consolas, monospace;
    cursor: pointer;
  }
  .chip:hover {
    border-color: var(--k-accent);
    color: var(--k-accent);
  }
  .chip.gui {
    border-style: dashed;
  }
  .chip.pkg {
    font-family: inherit;
  }
  main {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: #0b0d12;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 36px;
    padding: 0 6px;
    border-bottom: 1px solid var(--k-border);
    background: var(--k-content-bg);
  }
  .ttab {
    display: flex;
    align-items: center;
    height: 28px;
    border-radius: 7px;
    color: var(--k-text-dim);
  }
  .ttab.on {
    background: var(--k-input);
    color: var(--k-text);
  }
  .ttab.dead .tname {
    text-decoration: line-through;
    opacity: 0.6;
  }
  .tname,
  .tx,
  .tnew {
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 0.85em;
    cursor: pointer;
  }
  .tname {
    padding: 0 4px 0 10px;
    height: 100%;
  }
  .tx {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 5px;
    opacity: 0.6;
  }
  .tx:hover,
  .tnew:hover {
    opacity: 1;
    background: color-mix(in srgb, var(--k-text) 10%, transparent);
  }
  .newwrap {
    position: relative;
  }
  .tnew {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    color: var(--k-text-dim);
  }
  .menu {
    position: absolute;
    top: 32px;
    left: 0;
    z-index: 5;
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
    text-align: left;
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--k-text);
    font: inherit;
    font-size: 0.88em;
    cursor: pointer;
  }
  .menu button:hover:not(:disabled) {
    background: var(--k-input);
  }
  .menu button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .hint {
    margin-left: auto;
    padding-right: 6px;
    font-size: 0.8em;
    color: #ffb35c;
  }
  .screen {
    flex: 1;
    min-height: 0;
    padding: 6px 0 0 8px;
  }
  .empty {
    position: absolute;
    inset: 36px 0 0;
    display: grid;
    place-items: center;
    color: var(--k-text-dim);
    font-size: 0.9em;
    pointer-events: none;
  }
</style>
