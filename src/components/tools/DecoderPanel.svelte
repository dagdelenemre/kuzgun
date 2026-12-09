<script lang="ts">
  // Kodçözücü: işlemleri zincirle (tarif), sonuç her değişiklikte yeniden hesaplanır.
  import Icon from "../Icon.svelte";
  import { tools } from "../../lib/tools.svelte";
  import { OPS, opById, runRecipe, suggest } from "../../lib/codec";
  import { t } from "../../lib/i18n.svelte";

  let input = $state("");
  let recipe = $state<string[]>([]);
  let output = $state("");
  let error = $state("");
  let pick = $state("b64dec");

  // Sağ tık / başka panelden gelen girdi: önerilen işlemle başla.
  $effect(() => {
    void tools.decoderSeq;
    if (tools.decoderSeq === 0) return;
    input = tools.decoderInput;
    const s = suggest(input);
    recipe = s ? [s] : [];
  });

  $effect(() => {
    const ids = [...recipe];
    const text = input;
    runRecipe(text, ids).then((r) => {
      output = r.output;
      error = r.error ?? "";
    });
  });

  const hint = $derived(suggest(input));
  const GROUPS = ["decode", "encode", "hash", "format", "text"] as const;
</script>

<div class="scroll">
  <h4>{t("tools.dec.input")} <span class="muted">({input.length})</span></h4>
  <textarea class="field area" rows="5" bind:value={input} spellcheck="false" placeholder={t("tools.dec.placeholder")}></textarea>

  <h4>{t("tools.dec.recipe")}</h4>
  <div class="recipe">
    {#each recipe as id, i (i)}
      <span class="step">
        <span class="muted">{i + 1}.</span> {opById(id)?.label}
        <button class="icon-btn mini" onclick={() => (recipe = recipe.filter((_, j) => j !== i))}><Icon name="x" size={11} /></button>
      </span>
    {/each}
    {#if hint && !recipe.length}
      <button class="chip on" onclick={() => (recipe = [hint])}>{t("tools.dec.suggest", { op: opById(hint)?.label ?? "" })}</button>
    {/if}
  </div>
  <div class="bar add">
    <select class="field" style="flex:1" bind:value={pick}>
      {#each GROUPS as g (g)}
        <optgroup label={t(`tools.dec.group.${g}`)}>
          {#each OPS.filter((o) => o.group === g) as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </optgroup>
      {/each}
    </select>
    <button class="btn" onclick={() => (recipe = [...recipe, pick])}><Icon name="plus" size={12} /> {t("tools.dec.add")}</button>
    <button class="btn" onclick={() => (recipe = [])}>{t("tools.dec.clear")}</button>
  </div>

  <h4>{t("tools.dec.output")} <span class="muted">({output.length})</span></h4>
  {#if error}<pre class="err">{error}</pre>{/if}
  <textarea class="field area out" rows="8" readonly value={output}></textarea>
  <div class="bar">
    <button class="btn" onclick={() => navigator.clipboard.writeText(output)}>{t("tools.copy")}</button>
    <button class="btn" onclick={() => { input = output; recipe = []; }}><Icon name="arrow-left" size={12} /> {t("tools.dec.to_input")}</button>
  </div>
</div>

<style>
  .area {
    display: block;
    width: calc(100% - 24px);
    margin: 0 12px;
  }
  .out {
    background: color-mix(in srgb, var(--k-input) 60%, transparent);
  }
  .recipe {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 0 12px;
    min-height: 24px;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 24px;
    padding: 0 2px 0 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--k-accent) 18%, transparent);
    font-size: 0.9em;
  }
  .add {
    border-bottom: 0;
  }
</style>
