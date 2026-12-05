<script lang="ts">
  import { onMount } from 'svelte';
  import Actions from './components/Actions.svelte';
  import CrossSection from './components/CrossSection.svelte';
  import FieldTab from './components/FieldTab.svelte';
  import LossTab from './components/LossTab.svelte';
  import MaterialsDialog, { type DialogRequest } from './components/MaterialsDialog.svelte';
  import ParamForm from './components/ParamForm.svelte';
  import ReturnTab from './components/ReturnTab.svelte';
  import Results from './components/Results.svelte';
  import { Cancelled, Engine } from './lib/engine';
  import * as F from './lib/form';
  import { checkMaterial, lineTypes, loadMeta, materialLibrary, materialValuesAt, searchMaterials, paramDefaults, paramSpecs, schematicOf, wavelengthOf } from './lib/meta';
  import { applyTheme, loadSettings, saveSettings, type FieldMode, type Settings, type Theme, loadTargets } from './lib/settings';
  import type { AnalysisResult, LineInfo, Material, MaterialClass, ParamSet, ParamSpec } from './lib/types';
  import { parseNumber, type UnitSystem } from './lib/units';

  type Tab = 'cross-section' | 'results' | 'field' | 'return-current' | 'loss';

  const engine = new Engine();
  const tabs: [Tab, string][] = [
    ['cross-section', 'Cross-section'],
    ['results', 'Results'],
    ['field', 'Field'],
    ['return-current', 'Return current'],
    ['loss', 'Loss vs f'],
  ];
  const settings: Settings = loadSettings();

  let ready = $state(false);
  let fatal = $state('');
  let line = $state<LineInfo | undefined>();
  let specs = $state<ParamSpec[]>([]);
  let defaults = $state<ParamSet>({});
  let form = $state<F.FormState>({});
  let library = $state.raw<Material[]>([]);
  /** the user's own materials, kept in the settings (local storage) */
  let ownMaterials = $state.raw<Material[]>([]);
  const mats = $derived<F.Materials>({ library, own: ownMaterials, valuesAt: materialValuesAt });
  const searchWithOwn = (cls: MaterialClass, query: string) => searchMaterials(cls, query, ownMaterials);
  /** the material dialog, while open */
  let dialogRequest = $state<DialogRequest | undefined>();
  let wavelength: F.Wavelength = () => undefined;
  let synthTarget = $state('');
  /** the synthesis target values as typed, one per quantity */
  let targetValues = $state<Record<string, string>>({});
  // electrical length to reach in degrees; empty keeps the line length
  let synthPhase = $state('');
  let theme = $state<Theme>(settings.theme);
  let units = $state<UnitSystem>(settings.units);
  let tab = $state<Tab>('cross-section');
  let lossFmaxText = $state(settings.lossFmaxText);
  let lossFmaxUnit = $state(settings.lossFmaxUnit);
  let lossLog = $state(settings.lossLog);
  let lossFminText = $state(settings.lossFminText);
  let lossFminUnit = $state(settings.lossFminUnit);
  let fieldMode = $state<FieldMode>(settings.fieldMode);
  let showEq = $state(settings.showEq);
  let showMesh = $state(settings.showMesh);
  let dbRange = $state(settings.dbRange);
  // counts results (the loss plot resets its view); false after a cancel threw the result away
  let generation = $state(0);
  let canSample = $state(false);

  let busy = $state(false);
  let status = $state('Ready');
  let statusKind = $state<'info' | 'error' | 'ok'>('info');
  let invalidKey = $state<string | null>(null);
  /** the groups of the form that are folded away */
  let collapsed = $state<string[]>([...settings.collapsed]);
  let result = $state<AnalysisResult | undefined>();

  const controls = $derived(F.controlSet(defaults, form));
  // the synthesis targets the structure offers, and the chosen one among them (else the first)
  const targets = $derived(line ? line.synth_targets.filter((t) => F.isVisible(t.visible_when, controls)) : []);
  const target = $derived(targets.some((t) => t.id === synthTarget) ? synthTarget : (targets[0]?.id ?? ''));
  const quantity = $derived(targets.find((t) => t.id === target)?.quantity ?? 'Z0');
  const secondQuantity = $derived(targets.find((t) => t.id === target)?.second ?? undefined);
  /** the mode shown in the return-current and loss tabs (of a pair) */
  let shownMode = $state(0);
  /** the excitation shown in the field tab (of a pair) */
  let excitation = $state(0);
  const modes = $derived(result?.summary.modes ?? []);
  const shown = $derived(modes[shownMode] ? shownMode : 0);

  // the parameters as currently typed, if they are valid (sketch and loss plot follow the form)
  const current = $derived.by(() => {
    if (!line) return undefined;
    try {
      return F.toParams(specs, defaults, form, wavelength, ownMaterials);
    } catch {
      return undefined;
    }
  });
  const sketch = $derived.by(() => {
    if (!line || !current) return undefined;
    try {
      return schematicOf(line.id, current);
    } catch {
      return undefined;
    }
  });
  const formFHz = $derived(typeof current?.f === 'number' ? current.f : undefined);

  onMount(async () => {
    try {
      await loadMeta();
      library = materialLibrary();
      // a stored material that the solver would refuse is dropped
      ownMaterials = settings.materials.filter((m) => {
        try {
          return checkMaterial(m) === undefined;
        } catch {
          return false;
        }
      });
      const first = lineTypes()[0];
      if (!first) throw new Error('no line types in the module');
      selectLine(first);
      ready = true;
    } catch (e) {
      fatal = e instanceof Error ? e.message : String(e);
    }
  });

  $effect(() => {
    applyTheme(theme);
    settings.theme = theme;
    settings.collapsed = $state.snapshot(collapsed);
    settings.units = units;
    settings.lossFmaxText = lossFmaxText;
    settings.lossFmaxUnit = lossFmaxUnit;
    settings.lossLog = lossLog;
    settings.lossFminText = lossFminText;
    settings.lossFminUnit = lossFminUnit;
    settings.fieldMode = fieldMode;
    settings.showEq = showEq;
    settings.showMesh = showMesh;
    settings.dbRange = Number.isFinite(dbRange) ? dbRange : 40;
    saveSettings(settings);
  });

  function selectLine(l: LineInfo) {
    line = l;
    specs = paramSpecs(l.id);
    defaults = paramDefaults(l.id);
    wavelength = wavelengthOf(l.id);
    let f = F.newForm(specs, defaults, wavelength);
    const saved = settings.lines[l.id];
    f = F.loadSaved(specs, mats, f, saved?.form);
    form = f;
    synthTarget = l.synth_targets.some((t) => t.id === saved?.synthTarget) ? saved!.synthTarget! : (l.synth_targets[0]?.id ?? '');
    targetValues = loadTargets(saved, l.synth_targets);
    synthPhase = saved?.synthPhase ?? '';
  }

  function persist() {
    if (!line) return;
    settings.lines[line.id] = { form: F.toSaved(form), synthTarget, targets: $state.snapshot(targetValues), synthPhase };
    saveSettings(settings);
  }

  function toggleGroup(name: string, open: boolean) {
    if (open !== collapsed.includes(name)) return;
    collapsed = open ? collapsed.filter((g) => g !== name) : [...collapsed, name];
  }

  function edit(next: F.FormState) {
    // the values of the picked dielectrics follow the frequency as it is typed
    form = F.refreshMaterials(specs, mats, next);
    invalidKey = null;
    persist();
  }

  const onText = (key: string, text: string) => {
    const cur = form[key];
    if (cur?.kind === 'quantity') edit({ ...form, [key]: { ...cur, text } });
  };
  const onUnit = (key: string, unit: string) => edit(F.changeUnit(specs, defaults, form, key, unit, wavelength));
  const onFlag = (key: string, value: boolean) => edit({ ...form, [key]: { kind: 'flag', value } });
  const onChoice = (key: string, index: number) => edit({ ...form, [key]: { kind: 'choice', index } });
  const onMaterial = (key: string, id: string) => edit(F.pickMaterial(specs, mats, form, key, id));
  function onMaterialAction(key: string, action: 'save' | 'manage') {
    const spec = specs.find((s) => s.key === key);
    const st = form[key];
    if (!spec || !('Material' in spec.kind) || st?.kind !== 'material') return;
    dialogRequest =
      action === 'save'
        ? { kind: 'new', cls: spec.kind.Material.class, properties: F.typedProperties(specs, form, key), assignTo: key }
        : { kind: 'manage', id: st.id === F.CUSTOM ? undefined : st.id };
  }

  /** Replace the own materials: the form follows (a deleted one becomes Custom), and they are stored. */
  function setOwnMaterials(list: Material[]) {
    ownMaterials = list;
    settings.materials = list;
    edit(F.ownMaterialsChanged(specs, mats, form));
  }
  function saveMaterial(m: Material, assignTo: string | undefined) {
    const i = ownMaterials.findIndex((x) => x.id === m.id);
    setOwnMaterials(i < 0 ? [...ownMaterials, m] : ownMaterials.map((x, k) => (k === i ? m : x)));
    if (assignTo) edit(F.pickMaterial(specs, mats, form, assignTo, m.id));
  }

  function setStatus(text: string, kind: 'info' | 'error' | 'ok' = 'info') {
    status = text;
    statusKind = kind;
  }

  function collect(): ParamSet | undefined {
    try {
      return F.toParams(specs, defaults, form, wavelength, ownMaterials);
    } catch (e) {
      if (e instanceof F.FormError) {
        invalidKey = e.key;
        const group = specs.find((s) => s.key === e.key)?.group;
        if (group) toggleGroup(group, true);
      }
      setStatus(e instanceof Error ? e.message : String(e), 'error');
      return undefined;
    }
  }

  async function run(start: (p: ParamSet, onProgress: (text: string) => void) => Promise<AnalysisResult>) {
    const params = collect();
    if (!params || !line) return;
    busy = true;
    setStatus('Starting ...');
    const t0 = performance.now();
    const seconds = () => ((performance.now() - t0) / 1000).toFixed(1);
    try {
      const r = await start(params, (t) => setStatus(`[${seconds().padStart(5)} s]  ${t}`));
      result = r;
      generation += 1;
      if (tab === 'cross-section') tab = 'results';
      canSample = engine.canSample;
      if (r.params) form = F.setParams(specs, form, r.params, wavelength);
      persist();
      const z0 = r.summary.modes[0]?.z0;
      const pair = r.summary.pair;
      // the status texts are those of the desktop app
      const headline = pair ? `Zdiff = ${pair.z_diff.toFixed(3)} Ohm, Zcomm = ${pair.z_comm.toFixed(3)} Ohm` : `Z0 = ${z0?.toFixed(3)} Ohm`;
      setStatus(`Done in ${seconds()} s: ${headline}, ${r.summary.accuracy?.nodes ?? 0} nodes`, 'ok');
    } catch (e) {
      if (e instanceof Cancelled) setStatus(`Cancelled after ${seconds()} s`);
      else setStatus(e instanceof Error ? e.message : String(e), 'error');
    } finally {
      canSample = engine.canSample;
      busy = false;
    }
  }

  const analyze = () => run((p, progress) => engine.analyze(line!.id, p, progress));

  function synthesize() {
    const typed = targetValues[quantity] ?? '';
    const z0 = parseNumber(typed);
    if (z0 === undefined || z0 <= 0) {
      setStatus(`Target ${quantity}: enter a positive number`, 'error');
      return;
    }
    // the phase is optional: the line length follows from it (and eps_eff) after the Z0 synthesis
    let phase: number | undefined;
    if (synthPhase.trim() !== '') {
      phase = parseNumber(synthPhase);
      if (phase === undefined || phase <= 0) {
        setStatus('Target phase: enter a positive number of degrees or leave it empty', 'error');
        return;
      }
    }
    let second: number | undefined;
    if (secondQuantity) {
      const typedSecond = targetValues[secondQuantity] ?? '';
      second = parseNumber(typedSecond);
      if (second === undefined || second <= 0) {
        setStatus(`Target ${secondQuantity}: enter a positive number`, 'error');
        return;
      }
    }
    persist();
    return run((p, progress) => engine.synthesize(line!.id, p, target, z0, second, phase, progress));
  }
</script>

<svelte:head>
  <title>Transverse{line ? ` – ${line.name}` : ''}</title>
</svelte:head>

{#snippet modeSelector()}
  {#if modes.length > 1}
    <label class="shown-mode">Shown mode
      <select value={String(shown)} onchange={(e) => (shownMode = Number(e.currentTarget.value))}>
        {#each modes as m, k (m.name)}
          <option value={String(k)}>{m.name === 'even' ? 'Even (common)' : 'Odd (differential)'}</option>
        {/each}
      </select>
    </label>
  {/if}
{/snippet}

{#if fatal}
  <main class="fatal"><h1>Transverse</h1><p>The calculation module could not be loaded: {fatal}</p></main>
{:else if !ready || !line}
  <main class="fatal"><p>Loading…</p></main>
{:else}
  <div class="app">
  <header>
    <h1>Transverse</h1>
    <span class="line">{line.name}</span>
    <span class="spacer"></span>
    <button type="button" title="Own materials: make, edit, import and export" onclick={() => (dialogRequest = { kind: 'manage' })}>Materials…</button>
    <label class="theme" title="Lengths, losses and field strengths in the results and plots">
      Units
      <select bind:value={units}>
        <option value="metric">Metric</option>
        <option value="imperial">Imperial</option>
      </select>
    </label>
    <label class="theme">
      Theme
      <select bind:value={theme}>
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </select>
    </label>
  </header>

  <div class="layout">
    <aside class="side">
      <section class="form" aria-label="Parameters">
        <ParamForm {specs} {form} {controls} presets={line.presets} onPreset={(p) => edit(F.applyPreset(form, p))} {mats} searchMaterials={searchWithOwn} {invalidKey} {collapsed} onToggle={toggleGroup} {onText} {onUnit} {onFlag} {onChoice} {onMaterial} {onMaterialAction} />
      </section>
      <div class="pinned">
        <Actions
          {targets}
          {target}
          {quantity}
          {secondQuantity}
          bind:values={targetValues}
          bind:phase={synthPhase}
          {busy}
          onTarget={(id) => {
            synthTarget = id;
            persist();
          }}
          onChange={persist}
          onAnalyze={analyze}
          onSynthesize={synthesize}
          onCancel={() => engine.cancel()}
        />
      </div>
    </aside>
    <section class="output" aria-label="Results">
      <div class="tabs" role="tablist" aria-label="Views">
        {#each tabs as [id, label]}
          <button role="tab" aria-selected={tab === id} class="tab" class:active={tab === id} onclick={() => (tab = id)}>{label}</button>
        {/each}
      </div>
      <div class="tabbody">
      {#if tab === 'results'}
        {#if result}
          <Results {result} {units} />
        {:else}
          <p class="hint">No result yet. Press Analyze or Synthesize.</p>
        {/if}
      {:else if tab === 'cross-section'}
        {#if sketch}
          <CrossSection {sketch} />
        {:else}
          <p class="hint">{current ? 'This line type has no sketch.' : 'Fix the invalid parameter to see the sketch.'}</p>
        {/if}
      {:else if tab === 'return-current'}
        {@const split = modes[shown]?.split}
        {#if split}
          {@render modeSelector()}
          <ReturnTab {split} generation={generation * 2 + shown} {units} />
        {:else}
          <p class="hint">No result yet. Press Analyze or Synthesize.</p>
        {/if}
      {:else if tab === 'field'}
        {#if result?.summary.has_field}
          <FieldTab
            {engine}
            {canSample}
            {generation}
            {units}
            accuracy={result.summary.accuracy}
            bind:mode={fieldMode}
            bind:showEq
            bind:showMesh
            bind:dbRange
            bind:excitation
          />
        {:else}
          <p class="hint">No result yet. Press Analyze or Synthesize.</p>
        {/if}
      {:else if result}
        {@const mode = modes[shown]}
        {#if mode}
          {@render modeSelector()}
          <LossTab
            {engine}
            {canSample}
            generation={generation * 2 + shown}
            mode={shown}
            impedance={[mode.name === 'odd' ? 'Zodd (per trace)' : mode.name === 'even' ? 'Zeven (per trace)' : 'Z0', mode.z0]}
            fHz={mode.f_hz}
            {formFHz}
            {units}
            fmaxText={lossFmaxText}
            fmaxUnit={lossFmaxUnit}
            dielectrics={result?.summary.dielectrics}
            onFmax={(t, u) => {
              lossFmaxText = t;
              lossFmaxUnit = u;
            }}
            log={lossLog}
            onLog={(on) => (lossLog = on)}
            fminText={lossFminText}
            fminUnit={lossFminUnit}
            onFmin={(t, u) => {
              lossFminText = t;
              lossFminUnit = u;
            }}
          />
        {/if}
      {:else}
        <p class="hint">No result yet. Press Analyze or Synthesize.</p>
      {/if}
      </div>
    </section>
  </div>

  <footer class="status {statusKind}" role="status">
    {#if busy}<span class="spinner" aria-hidden="true"></span>{/if}
    {status}
  </footer>
  </div>
  {#if dialogRequest}
    <MaterialsDialog
      request={dialogRequest}
      own={ownMaterials}
      {library}
      search={searchMaterials}
      fHz={formFHz}
      uses={(id) => F.fieldsUsing(specs, form, id)}
      onSave={saveMaterial}
      onDelete={(id) => setOwnMaterials(ownMaterials.filter((m) => m.id !== id))}
      onImport={(added) => setOwnMaterials([...ownMaterials, ...added])}
      onClose={() => (dialogRequest = undefined)}
    />
  {/if}
{/if}

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  h1 {
    margin: 0 6px 0 0;
    font-size: 18px;
  }
  .line {
    color: var(--muted);
  }
  .spacer {
    flex: 1;
  }
  .theme {
    color: var(--muted);
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .theme + .theme {
    margin-left: 14px;
  }
  .theme select {
    width: 88px;
    color: var(--text);
  }
  .app {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }
  .layout {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 430px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
  }
  /* the form scrolls, the card with the actions stays in view below it */
  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
    padding: 10px 4px 0 10px;
  }
  .form {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    padding-right: 6px;
    scrollbar-width: thin;
    border-bottom: 1px solid var(--border);
  }
  .pinned {
    padding: 6px 6px 8px 0;
  }
  .output {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 8px 14px;
  }
  /* the plots take the height that is left */
  .tabbody {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    column-gap: 22px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 8px;
    padding-bottom: 4px;
  }
  .tab {
    height: 30px;
    padding: 0;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    background: none;
    color: var(--muted);
  }
  .tab:enabled:hover {
    background: none;
    border-color: transparent;
    border-bottom-color: var(--border);
  }
  .tab.active,
  .tab.active:enabled:hover {
    border-bottom-color: var(--accent);
    color: var(--text);
    font-weight: 600;
  }
  .hint {
    color: var(--muted);
  }
  .status {
    flex: none;
    padding: 5px 14px;
    white-space: pre-wrap;
    background: var(--panel);
    border-top: 1px solid var(--border);
    color: var(--muted);
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .status.error {
    color: var(--danger);
  }
  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .fatal {
    padding: 24px;
  }
  @media (max-width: 800px) {
    .app {
      height: auto;
      min-height: 100dvh;
    }
    .layout {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto;
    }
    .side {
      border-right: none;
      padding: 10px 10px 0;
    }
    .form {
      overflow: visible;
      padding-right: 0;
    }
    .pinned {
      position: sticky;
      bottom: 0;
      z-index: 1;
      background: var(--bg);
      padding-right: 0;
    }
  }
</style>
