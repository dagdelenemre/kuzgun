<script lang="ts">
  // Aktif çalışma alanının ağ modu. Tıklayınca palet "Ağ:" süzgeciyle açılır.
  import Icon from "./Icon.svelte";
  import { app } from "../lib/store.svelte";
  import { t } from "../lib/i18n.svelte";
  import { openPalette } from "../lib/palette";

  const ICON = { direct: "globe", antidpi: "shield", tor: "onion", wireguard: "lock", proxy: "plug" } as const;

  const mode = $derived(app.netMode);
  const label = $derived.by(() => {
    if (mode === "tor" && app.tor.state === "starting") return t("net.tor_starting", { p: Math.round(app.tor.progress * 100) });
    if (mode === "tor" && app.tor.state === "error") return t("net.tor_error");
    if (mode === "wireguard" && app.wg.state === "connecting") return t("net.wg_connecting");
    if (mode === "wireguard" && app.wg.state === "error") return t("net.wg_error");
    return t(`net.mode.${mode}`);
  });
  const problem = $derived(
    (mode === "tor" && app.tor.state === "error") ||
      (mode === "wireguard" && app.wg.state === "error") ||
      app.netError?.workspace === app.activeWorkspace,
  );
  const busy = $derived((mode === "tor" && app.tor.state === "starting") || (mode === "wireguard" && app.wg.state === "connecting"));
  const detail = $derived(
    mode === "tor" ? app.tor.message : mode === "wireguard" ? app.wg.message : "",
  );
</script>

<button
  class="net {mode}"
  class:problem
  class:busy
  title={[t("net.choose"), detail].filter(Boolean).join("\n")}
  onclick={() => openPalette(t("net.set", { mode: "" }).trim())}
>
  <Icon name={ICON[mode]} size={13} />
  <span>{label}</span>
  {#if app.workspace?.ephemeral}<span class="eph">{t("workspace.ephemeral_badge")}</span>{/if}
</button>

<style>
  .net {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--k-border);
    border-radius: 999px;
    background: transparent;
    color: var(--k-text-dim);
    font-size: 0.85em;
    white-space: nowrap;
    max-width: 100%;
    overflow: hidden;
    transition: background var(--k-anim), color var(--k-anim), border-color var(--k-anim);
  }
  .net:hover {
    background: var(--k-hover);
    color: var(--k-text);
  }
  .net.tor {
    color: #c48cff;
    border-color: color-mix(in srgb, #c48cff 40%, transparent);
  }
  .net.antidpi {
    color: #5ad1a0;
    border-color: color-mix(in srgb, #5ad1a0 40%, transparent);
  }
  .net.wireguard {
    color: #5cc8ff;
    border-color: color-mix(in srgb, #5cc8ff 40%, transparent);
  }
  .net.proxy {
    color: #ffb35c;
    border-color: color-mix(in srgb, #ffb35c 40%, transparent);
  }
  .net.problem {
    color: #ff7b7b;
    border-color: color-mix(in srgb, #ff7b7b 50%, transparent);
  }
  .net.busy span {
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
  .eph {
    padding: 0 5px;
    border-radius: 6px;
    background: var(--k-hover);
    color: var(--k-text);
    font-size: 0.9em;
  }
</style>
