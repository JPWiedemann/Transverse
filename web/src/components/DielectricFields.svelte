<script lang="ts">
  // The fields of a dielectric in the material dialog: the model chooser and the entries of each model. The same
  // as the desktop app's (materials_dialog/dielectric.rs).
  import * as D from '../lib/materialDraft';
  import { FREQ_UNITS, formatG } from '../lib/units';

  interface Props {
    draft: D.Draft;
    error: D.DraftError | undefined;
  }
  let { draft = $bindable(), error }: Props = $props();

  /** the box that takes pasted rows, while open, and what the last paste did */
  let pasteText = $state<string | undefined>();
  let pasteNote = $state<string | undefined>();

  const fieldError = (field: string) => (error?.field === field ? error.message : undefined);
  const derived = $derived(draft.model === 'Wideband' && draft.entry === 'Point' ? D.derived($state.snapshot(draft) as D.Draft) : null);
  const round = (v: number) => formatG(Math.round(v * 1e4) / 1e4);

  function setEntry(entry: D.WidebandEntry) {
    if (entry !== draft.entry) draft = D.setEntry($state.snapshot(draft) as D.Draft, entry);
  }

  function takeRows() {
    const r = D.pasteRows($state.snapshot(draft) as D.Draft, pasteText ?? '');
    draft = r.draft;
    pasteNote = r.note;
    pasteText = undefined;
  }
</script>

{#snippet err(field: string)}
  {#if fieldError(field)}<span class="error">{fieldError(field)}</span>{/if}
{/snippet}

{#snippet units(label: string, get: () => string, set: (u: string) => void)}
  <select aria-label={label} value={get()} onchange={(e) => set(e.currentTarget.value)}>
    {#each FREQ_UNITS as [u] (u)}<option value={u}>{u}</option>{/each}
  </select>
{/snippet}

<label for="md-model">Model</label>
<select id="md-model" class="model" bind:value={draft.model}>
  {#each D.MODELS as [m, label] (m)}<option value={m}>{label}</option>{/each}
</select>

{#if draft.model === 'Constant'}
  <label for="md-er">er</label>
  <input id="md-er" type="text" inputmode="decimal" class="num" bind:value={draft.er} />
  {@render err('er')}
  <label for="md-tand">tan d</label>
  <input id="md-tand" type="text" inputmode="decimal" class="num" bind:value={draft.tand} />
  {@render err('tand')}
  <span></span><span class="hint">The same values at every frequency.</span>
{:else if draft.model === 'Wideband'}
  <span>Entered as</span>
  <span class="row" role="radiogroup" aria-label="Entered as">
    <button type="button" role="radio" aria-checked={draft.entry === 'Point'} class:on={draft.entry === 'Point'} onclick={() => setEntry('Point')}>Dk/Df at one frequency</button>
    <button type="button" role="radio" aria-checked={draft.entry === 'Parameters'} class:on={draft.entry === 'Parameters'} onclick={() => setEntry('Parameters')}>Model parameters</button>
  </span>
  {#if draft.entry === 'Point'}
    <label for="md-er">er</label>
    <input id="md-er" type="text" inputmode="decimal" class="num" bind:value={draft.er} />
    {@render err('er')}
    <label for="md-tand">tan d</label>
    <input id="md-tand" type="text" inputmode="decimal" class="num" bind:value={draft.tand} />
    {@render err('tand')}
    <label for="md-freq">At</label>
    <span class="row">
      <input id="md-freq" type="text" inputmode="decimal" class="num" bind:value={draft.freq} />
      {@render units('Frequency unit', () => draft.freq_unit, (u) => (draft.freq_unit = u))}
    </span>
    {@render err('freq')}
    <span></span>
    <span class="hint">
      {derived ? `eps_inf ${round(derived.eps_inf)}, delta_eps ${round(derived.delta)}` : 'Djordjevic-Sarkar: the slow change of a laminate, through this point.'}
    </span>
  {:else}
    <label for="md-epsinf">eps_inf</label>
    <input id="md-epsinf" type="text" inputmode="decimal" class="num" bind:value={draft.eps_inf} />
    {@render err('eps_inf')}
    <label for="md-delta">delta_eps</label>
    <input id="md-delta" type="text" inputmode="decimal" class="num" bind:value={draft.delta} />
    {@render err('delta')}
  {/if}
  <details class="span">
    <summary>Relaxation band</summary>
    <div class="sub">
      {#each [0, 1] as k (k)}
        <label for="md-band{k}">{k === 0 ? 'From' : 'To'}</label>
        <span class="row">
          <input id="md-band{k}" type="text" inputmode="decimal" class="num" bind:value={draft.band[k]![0]} />
          {@render units(`Band ${k === 0 ? 'start' : 'end'} unit`, () => draft.band[k]![1], (u) => (draft.band[k]![1] = u))}
        </span>
      {/each}
      <span></span><span class="hint">The loss is spread evenly (in log f) over this band; 1 kHz to 1 THz is usual.</span>
    </div>
  </details>
  {@render err('band')}
{:else if draft.model === 'Debye'}
  <label for="md-dinf">eps_inf</label>
  <input id="md-dinf" type="text" inputmode="decimal" class="num" bind:value={draft.debye_inf} />
  {@render err('debye_inf')}
  <span></span>
  <table aria-label="Poles">
    <thead>
      <tr>
        <th>Step delta_eps</th>
        <th>Pole frequency {@render units('Pole frequency unit', () => draft.pole_unit, (u) => (draft.pole_unit = u))}</th>
        <th></th>
      </tr>
    </thead>
    <tbody>
      {#each draft.poles as pole, k (k)}
        <tr>
          <td><input type="text" inputmode="decimal" class="num" aria-label="Step of pole {k + 1}" bind:value={pole[0]} /></td>
          <td><input type="text" inputmode="decimal" class="num" aria-label="Frequency of pole {k + 1}" bind:value={pole[1]} /></td>
          <td><button type="button" title="Remove the pole" disabled={draft.poles.length < 2} onclick={() => draft.poles.splice(k, 1)}>−</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  <span></span>
  <span class="row"><button type="button" onclick={() => draft.poles.push(['0.1', draft.poles.at(-1)?.[1] ?? '1'])}>+ Pole</button></span>
  {@render err('poles')}
  <span></span><span class="hint">er = eps_inf + Σ delta_eps / (1 + j f / f_pole): causal by construction.</span>
{:else}
  <div class="span">
    <table aria-label="Rows">
      <thead>
        <tr>
          <th>Frequency {@render units('Row frequency unit', () => draft.row_unit, (u) => (draft.row_unit = u))}</th>
          <th>Dk (er)</th>
          <th>Df (tan d)</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each draft.rows as row, k (k)}
          <tr>
            {#each [0, 1, 2] as c (c)}
              <td><input type="text" inputmode="decimal" class="num" aria-label="{['Frequency', 'Dk', 'Df'][c]} of row {k + 1}" bind:value={row[c]} /></td>
            {/each}
            <td><button type="button" title="Remove the row" disabled={draft.rows.length < 3} onclick={() => draft.rows.splice(k, 1)}>−</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <span class="row buttons">
      <button type="button" onclick={() => draft.rows.push([...(draft.rows.at(-1) ?? ['', '', ''])] as [string, string, string])}>+ Row</button>
      <button
        type="button"
        title="Rows of frequency, Dk and Df from a spreadsheet"
        onclick={() => {
          pasteText = '';
          pasteNote = undefined;
        }}>Paste rows…</button
      >
    </span>
    {#if pasteText !== undefined}
      <p class="hint">Paste rows of frequency ({draft.row_unit}), Dk, Df: tabs, commas, semicolons or spaces between them.</p>
      <textarea rows="4" aria-label="Pasted rows" bind:value={pasteText}></textarea>
      <span class="row buttons">
        <button type="button" onclick={takeRows}>Take rows</button>
        <button type="button" onclick={() => (pasteText = undefined)}>Cancel</button>
      </span>
    {/if}
    {#if pasteNote}<p class="hint">{pasteNote}</p>{/if}
    {#if fieldError('rows')}<p class="error">{fieldError('rows')}</p>{/if}
    <p class="hint">Values are interpolated in log f between rows; outside the table its end values hold.</p>
  </div>
{/if}

<style>
  /* inside the editor's two-column grid */
  .span {
    grid-column: 1 / -1;
  }
  .sub {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 6px 8px;
    align-items: center;
    margin-top: 6px;
  }
  .model {
    width: 200px;
  }
  .num {
    width: 110px;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .buttons {
    margin-top: 6px;
  }
  button.on {
    border-color: var(--accent);
    font-weight: 600;
  }
  table {
    border-collapse: collapse;
  }
  th {
    text-align: left;
    font-weight: normal;
    color: var(--muted);
    padding: 0 8px 4px 0;
  }
  td {
    padding: 0 8px 4px 0;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: var(--mono);
  }
  p {
    margin: 4px 0;
  }
  .hint {
    color: var(--muted);
  }
  .error {
    grid-column: 2;
    color: var(--danger);
  }
</style>
