<script lang="ts">
  import type { FormState } from '../lib/form';
  import { atFrequency, frequencyText, isLocked, isVisible, type Materials } from '../lib/form';
  import type { MaterialClass, ParamSet, ParamSpec, Preset } from '../lib/types';
  import ParamField from './ParamField.svelte';

  interface Props {
    specs: ParamSpec[];
    form: FormState;
    controls: ParamSet;
    presets: Preset[];
    onPreset: (preset: Preset) => void;
    /** the built-in materials and their values at a frequency, for the material fields */
    mats: Materials;
    searchMaterials: (cls: MaterialClass, query: string) => { custom: boolean; ids: string[] };
    invalidKey: string | null;
    /** the groups that are folded away */
    collapsed: string[];
    onToggle: (group: string, open: boolean) => void;
    onText: (key: string, text: string) => void;
    onUnit: (key: string, unit: string) => void;
    onFlag: (key: string, value: boolean) => void;
    onChoice: (key: string, index: number) => void;
    onMaterial: (key: string, id: string) => void;
    onMaterialAction: (key: string, action: 'save' | 'manage') => void;
  }
  let { specs, form, controls, presets, onPreset, mats, searchMaterials, invalidKey, collapsed, onToggle, onText, onUnit, onFlag, onChoice, onMaterial, onMaterialAction }: Props =
    $props();

  const allMaterials = $derived([...mats.own, ...mats.library]);

  // only what the structure uses, in groups in the order of their first parameter; empty groups are left out
  const groups = $derived.by(() => {
    const out: { name: string; specs: ParamSpec[] }[] = [];
    for (const s of specs.filter((s) => isVisible(s.visible_when, controls))) {
      let g = out.find((x) => x.name === s.group);
      if (!g) out.push((g = { name: s.group, specs: [] }));
      g.specs.push(s);
    }
    return out;
  });
</script>

<!-- the presets are one set of buttons above the groups -->
{#if presets.length > 0}
  <div class="surface presets" role="group" aria-label="Presets">
    {#each presets as p (p.id)}
      <button type="button" title={p.label} onclick={() => onPreset(p)}>{p.label}</button>
    {/each}
  </div>
{/if}

{#each groups as g (g.name)}
  <details class="surface" open={!collapsed.includes(g.name)} ontoggle={(e) => onToggle(g.name, e.currentTarget.open)}>
    <summary>{g.name}</summary>
    <div class="form-grid">
      {#each g.specs as spec (spec.key)}
        {@const st = form[spec.key]}
        {#if st}
          <ParamField
            {spec}
            state={st}
            invalid={invalidKey === spec.key}
            locked={isLocked(specs, mats, form, spec.key)}
            at={atFrequency(specs, mats, form, spec.key) ? `@ ${frequencyText(specs, form) ?? '?'}` : undefined}
            materials={allMaterials}
            {searchMaterials}
            onMaterialAction={(action) => onMaterialAction(spec.key, action)}
            onText={(t) => onText(spec.key, t)}
            onUnit={(u) => onUnit(spec.key, u)}
            onFlag={(v) => onFlag(spec.key, v)}
            onChoice={(i) => onChoice(spec.key, i)}
            onMaterial={(id) => onMaterial(spec.key, id)}
          />
        {/if}
      {/each}
    </div>
  </details>
{/each}

<style>
  .surface {
    margin-bottom: 6px;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
    padding: 4px;
  }
  .presets button {
    padding: 0 4px;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  summary {
    cursor: pointer;
    font-size: 14.5px;
    font-weight: 600;
  }
  details[open] summary {
    margin-bottom: 6px;
  }
</style>
