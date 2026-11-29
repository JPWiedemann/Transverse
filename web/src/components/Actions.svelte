<script lang="ts">
  import type { SynthTarget } from '../lib/types';

  // The card below the form, as in the desktop app: the synthesis targets and the action buttons.
  interface Props {
    targets: SynthTarget[];
    target: string;
    quantity: string;
    secondQuantity: string | undefined;
    /** the target values as typed, one per quantity */
    values: Record<string, string>;
    /** electrical length to reach in degrees; empty keeps the line length */
    phase: string;
    busy: boolean;
    onTarget: (id: string) => void;
    onChange: () => void;
    onAnalyze: () => void;
    onSynthesize: () => void;
    onCancel: () => void;
  }
  let {
    targets,
    target,
    quantity,
    secondQuantity,
    values = $bindable(),
    phase = $bindable(),
    busy,
    onTarget,
    onChange,
    onAnalyze,
    onSynthesize,
    onCancel,
  }: Props = $props();

  const quantities = $derived(secondQuantity ? [quantity, secondQuantity] : [quantity]);
</script>

<div class="surface actions">
  <h2>Synthesis</h2>
  <div class="form-grid">
    <!-- first, because it decides which targets there are -->
    <label for="synth-target">Vary</label>
    <select id="synth-target" class="wide" value={target} disabled={busy} onchange={(e) => onTarget(e.currentTarget.value)}>
      {#each targets as t (t.id)}
        <option value={t.id}>{t.label}</option>
      {/each}
    </select>
    {#each quantities as q (q)}
      <label for="target-{q}">Target {q}</label>
      <input id="target-{q}" type="text" inputmode="decimal" bind:value={values[q]} disabled={busy} onchange={onChange} />
      <span class="fixed-unit">Ω</span>
    {/each}
    <label for="target-phase">Phase (optional)</label>
    <input id="target-phase" type="text" inputmode="decimal" aria-label="Target phase" placeholder="keep length" bind:value={phase} disabled={busy} onchange={onChange} />
    <span class="fixed-unit" title="Sets the line length for this phase; empty keeps the length">°</span>
  </div>
  <div class="buttons">
    <button class="primary" disabled={busy} onclick={onAnalyze}>Analyze</button>
    <button disabled={busy} onclick={onSynthesize}>Synthesize</button>
    <button disabled={!busy} onclick={onCancel}>Cancel</button>
  </div>
</div>

<style>
  h2 {
    margin: 0 0 6px;
    font-size: 14.5px;
  }
  .buttons {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-top: 10px;
  }
  .buttons button {
    height: 32px;
  }
</style>
