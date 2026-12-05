<script lang="ts">
  import type { FieldState } from '../lib/form';
  import { defaultUnit, unitOptions } from '../lib/form';
  import type { Material, MaterialClass, ParamSpec } from '../lib/types';
  import MaterialPicker from './MaterialPicker.svelte';

  interface Props {
    spec: ParamSpec;
    state: FieldState;
    invalid: boolean;
    /** set by a picked material: shown, not editable */
    locked: boolean;
    /** the frequency a dielectric's value is shown at ("@ 1 GHz"), in place of the unit */
    at?: string;
    /** own and built-in materials */
    materials: Material[];
    searchMaterials: (cls: MaterialClass, query: string) => { custom: boolean; ids: string[] };
    onMaterialAction: (action: 'save' | 'manage') => void;
    onText: (text: string) => void;
    onUnit: (unit: string) => void;
    onFlag: (value: boolean) => void;
    onChoice: (index: number) => void;
    onMaterial: (id: string) => void;
  }
  let { spec, state, invalid, locked, at, materials, searchMaterials, onMaterialAction, onText, onUnit, onFlag, onChoice, onMaterial }: Props = $props();

  const id = $derived(`p-${spec.key}`);
  const units = $derived(unitOptions(spec));
  const choices = $derived('Choice' in spec.kind ? spec.kind.Choice[0] : []);
</script>

{#if state.kind === 'flag'}
  <label class="flag">
    <input type="checkbox" checked={state.value} onchange={(e) => onFlag(e.currentTarget.checked)} />
    <span>{spec.label}</span>
  </label>
{:else}
  <label for={id}>{spec.label}</label>
  {#if state.kind === 'material'}
    {#if 'Material' in spec.kind}
      <MaterialPicker {id} cls={spec.kind.Material.class} value={state.id} {materials} search={searchMaterials} onPick={onMaterial} onAction={onMaterialAction} />
    {/if}
  {:else if state.kind === 'choice'}
    <select {id} class="wide" value={state.index} onchange={(e) => onChoice(Number(e.currentTarget.value))}>
      {#each choices as c, i}
        <option value={i}>{c}</option>
      {/each}
    </select>
  {:else}
    <input
      {id}
      type="text"
      inputmode="decimal"
      class:invalid
      disabled={locked}
      title={locked ? 'Set by the material. Pick "Custom" to edit it.' : undefined}
      value={state.text}
      oninput={(e) => onText(e.currentTarget.value)}
    />
    {#if at !== undefined}
      <span class="fixed-unit at" title="The value of the material at the frequency of the analysis">{at}</span>
    {:else if units.length > 0}
      <select aria-label="{spec.label} unit" value={state.unit} onchange={(e) => onUnit(e.currentTarget.value)}>
        {#each units as u}
          <option value={u}>{u}</option>
        {/each}
      </select>
    {:else}
      <span class="fixed-unit">{state.unit || defaultUnit(spec)}</span>
    {/if}
  {/if}
{/if}

<style>
  .at {
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .flag {
    grid-column: 1 / -1;
    min-height: 26px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
