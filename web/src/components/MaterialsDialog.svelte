<script lang="ts" module>
  import type { Material, MaterialClass } from '../lib/types';

  /** What the dialog opens with: a material to show, or a new one (from "Save as material…"). */
  export type DialogRequest =
    | { kind: 'manage'; id?: string }
    | { kind: 'new'; cls: MaterialClass; properties?: Material['properties']; assignTo?: string };
</script>

<script lang="ts">
  // The material dialog: the list of own and built-in materials on the left, the editor on the right, import
  // and export at the bottom. Own materials are edited in a draft that only reaches the form on Save. The same
  // dialog as the desktop app's (transverse-gui/src/app/materials_dialog.rs).
  import { isOwn, materialClass } from '../lib/form';
  import * as D from '../lib/materialDraft';
  import { formatG } from '../lib/units';
  import DielectricFields from './DielectricFields.svelte';
  import MaterialPreview from './MaterialPreview.svelte';

  interface Props {
    request: DialogRequest;
    own: Material[];
    library: Material[];
    search: (cls: MaterialClass, query: string, own: Material[]) => { ids: string[] };
    /** the analysis frequency of the form [Hz], marked in the preview */
    fHz: number | undefined;
    /** the labels of the form fields that show a material */
    uses: (id: string) => string[];
    onSave: (m: Material, assignTo: string | undefined) => void;
    onDelete: (id: string) => void;
    onImport: (added: Material[]) => void;
    onClose: () => void;
  }
  let { request, own, library, search, fHz, uses, onSave, onDelete, onImport, onClose }: Props = $props();

  type Next = { kind: 'select'; id: string } | { kind: 'tab'; cls: MaterialClass } | { kind: 'new'; cls: MaterialClass } | { kind: 'duplicate'; id: string } | { kind: 'close' };
  type Confirm = { kind: 'discard'; next: Next } | { kind: 'delete'; id: string };

  let dialog: HTMLDialogElement | undefined = $state();
  let fileInput: HTMLInputElement | undefined = $state();
  let selected = $state<string | undefined>();
  let draft = $state<D.Draft | undefined>();
  let query = $state('');
  /** the tab shown: the list, "New" and the editor follow it */
  let tab = $state<MaterialClass>('dielectric');
  let confirm = $state<Confirm | undefined>();
  let error = $state<D.DraftError | undefined>();
  let message = $state<{ text: string; error: boolean } | undefined>();
  let assignTo = $state<string | undefined>();

  const byId = (id: string | undefined) => own.find((m) => m.id === id) ?? library.find((m) => m.id === id);

  function select(id: string) {
    error = undefined;
    const m = byId(id);
    if (!m) return;
    selected = id;
    draft = isOwn(m) ? D.draftOf(m) : undefined;
    tab = materialClass(m);
  }

  // the request the dialog was opened with (read once)
  $effect.pre(() => {
    const r = request;
    if (r.kind === 'manage') {
      if (r.id) select(r.id);
    } else {
      draft = D.newDraft(D.nextId(own), r.cls, r.properties);
      tab = r.cls;
      assignTo = r.assignTo;
    }
  });
  $effect(() => dialog?.showModal());

  const shownId = $derived(draft?.id ?? selected);
  const builtin = $derived(draft ? undefined : library.find((m) => m.id === selected));

  /** Whether the draft holds changes that are not saved. */
  const dirty = $derived.by(() => {
    if (!draft) return false;
    if (draft.is_new) return true;
    const m = own.find((x) => x.id === draft!.id);
    return !m || !D.describes($state.snapshot(draft) as D.Draft, m);
  });

  /** Own and built-in materials of the tab together: by name, or best match first while searching (the order of
   * the wasm search, as in the desktop app). */
  const entries = $derived(search(tab, query, own).ids.map((id) => byId(id)).filter((m): m is Material => m !== undefined));

  function go(next: Next) {
    if (dirty) confirm = { kind: 'discard', next };
    else proceed(next);
  }

  function proceed(next: Next) {
    error = undefined;
    assignTo = undefined;
    if (next.kind === 'select') select(next.id);
    else if (next.kind === 'tab') {
      tab = next.cls;
      selected = undefined;
      draft = undefined;
    } else if (next.kind === 'new') {
      selected = undefined;
      draft = D.newDraft(D.nextId(own), next.cls);
    } else if (next.kind === 'duplicate') {
      const m = byId(next.id);
      if (!m) return;
      selected = undefined;
      draft = D.duplicate(m, own);
    } else {
      dialog?.close();
      onClose();
    }
  }

  function save() {
    if (!draft) return;
    const r = D.toMaterial($state.snapshot(draft) as D.Draft, own);
    if (D.isDraftError(r)) {
      error = r;
      return;
    }
    error = undefined;
    onSave(r, assignTo);
    assignTo = undefined;
    selected = r.id;
    draft = { ...draft, is_new: false, name: r.name };
    message = { text: `Saved '${r.name}'.`, error: false };
  }

  function confirmYes() {
    const c = confirm;
    confirm = undefined;
    if (c?.kind === 'discard') {
      draft = undefined;
      proceed(c.next);
    } else if (c?.kind === 'delete') {
      draft = undefined;
      selected = undefined;
      message = { text: 'Deleted.', error: false };
      onDelete(c.id);
    }
  }

  /** The open question: title, text and the answer that goes ahead. */
  const question = $derived.by(() => {
    const c = confirm;
    if (c?.kind === 'discard') {
      const name = draft?.name.trim();
      return { title: 'Discard changes?', text: `The changes to ${name ? `'${name}'` : 'the new material'} are not saved.`, yes: 'Discard' };
    }
    if (c?.kind === 'delete') {
      const name = own.find((m) => m.id === c.id)?.name ?? '';
      const used = uses(c.id);
      const text = used.length === 0 ? 'This cannot be undone.' : `It is used by ${used.join(', ')}. Those fields switch to Custom and keep their values.`;
      return { title: 'Delete material?', text: `Delete '${name}'? ${text}`, yes: 'Delete' };
    }
    return undefined;
  });

  /** The question is a small modal of its own on top of the dialog, which itself does not change. */
  function ask(node: HTMLDialogElement) {
    node.showModal();
    return { destroy: () => node.close() };
  }

  async function importFile(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = '';
    if (!file) return;
    try {
      const r = D.importText(await file.text(), own);
      let text = `Imported ${r.added.length} material(s).`;
      if (r.renamed.length > 0) text += ` Renamed: ${r.renamed.map(([, n]) => n).join(', ')}.`;
      if (r.skipped.length > 0) text += ` Skipped: ${r.skipped.map(([n, why]) => `${n} (${why})`).join(', ')}.`;
      message = { text, error: r.skipped.length > 0 };
      if (r.added.length > 0) onImport(r.added);
    } catch (err) {
      message = { text: `Import failed: ${err instanceof Error ? err.message : String(err)}`, error: true };
    }
  }

  function exportFile() {
    const url = URL.createObjectURL(new Blob([D.exportText(own)], { type: 'application/json' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'materials.json';
    a.click();
    URL.revokeObjectURL(url);
    message = { text: `Exported ${own.length} material(s).`, error: false };
  }

  function tip(m: Material): string {
    const values = D.summary(m);
    return m.source ? `${values}\n${m.source}` : values;
  }

  const fieldError = (field: string) => (error?.field === field ? error.message : undefined);
  /** what the preview shows of the draft (null while it is not valid) */
  const preview = $derived(draft?.class === 'dielectric' ? D.draftPreview($state.snapshot(draft) as D.Draft) : null);
</script>

{#snippet err(field: string)}
  {#if fieldError(field)}<span class="error">{fieldError(field)}</span>{/if}
{/snippet}

<dialog
  bind:this={dialog}
  aria-label="Materials"
  oncancel={(e) => {
    e.preventDefault();
    if (!confirm) go({ kind: 'close' });
  }}
>
  <h2>Materials</h2>
  <div class="tabs" role="tablist" aria-label="Material classes">
    {#each [['dielectric', 'Dielectrics'], ['conductor', 'Metals']] as const as [cls, name] (cls)}
      <button type="button" role="tab" class="tab" class:active={tab === cls} aria-selected={tab === cls} onclick={() => tab !== cls && go({ kind: 'tab', cls })}>{name}</button>
    {/each}
  </div>
  <div class="body">
    <div class="list">
      <div class="search">
        <input type="search" placeholder="Search…" aria-label="Search materials" bind:value={query} />
      </div>
      <div class="entries" role="listbox" aria-label="All materials">
        {#each entries as m (m.id)}
          <button
            type="button"
            role="option"
            aria-selected={shownId === m.id}
            class:selected={shownId === m.id}
            title={tip(m)}
            onclick={() => shownId !== m.id && go({ kind: 'select', id: m.id })}
            >{m.name}{#if !isOwn(m)}<span class="tag">built-in</span>{/if}</button
          >
        {:else}
          <div class="none">No match</div>
        {/each}
      </div>
      <div class="buttons">
        <button type="button" onclick={() => go({ kind: 'new', cls: tab })}>{tab === 'dielectric' ? 'New dielectric' : 'New metal'}</button>
        <button type="button" disabled={!shownId || draft?.is_new} onclick={() => shownId && go({ kind: 'duplicate', id: shownId })}>Duplicate</button>
        <button type="button" disabled={!shownId || draft?.is_new || !own.some((m) => m.id === shownId)} onclick={() => shownId && (confirm = { kind: 'delete', id: shownId })}>Delete</button>
      </div>
    </div>

    <div class="editor">
      {#if draft}
        <h3>{draft.is_new ? 'New' : 'Own'} {draft.class === 'dielectric' ? 'dielectric' : 'metal'}</h3>
        <div class="grid">
          <label for="md-name">Name</label>
          <input id="md-name" type="text" bind:value={draft.name} />
          {@render err('name')}
          {#if draft.class === 'dielectric'}
            <DielectricFields bind:draft {error} />
          {:else}
            <label for="md-sigma">Conductivity</label>
            <span class="row"><input id="md-sigma" type="text" inputmode="decimal" class="num" bind:value={draft.sigma} /> <span class="hint">MS/m</span></span>
            {@render err('sigma')}
            <label for="md-mu">Permeability</label>
            <span class="row"
              ><input id="md-mu" type="text" inputmode="decimal" class="num" placeholder="1" bind:value={draft.mu} />
              <span class="hint">{draft.mu_model && draft.mu.trim() === '' ? `${D.permeabilityText(draft.mu_model)}; a number replaces it` : 'relative, constant; empty: 1'}</span></span
            >
            {@render err('mu')}
          {/if}
          <label for="md-notes">Notes</label>
          <textarea id="md-notes" rows="2" bind:value={draft.notes}></textarea>
          {@render err('')}
        </div>
        {#if draft.class === 'dielectric'}<MaterialPreview material={preview} {fHz} />{/if}
        <div class="buttons">
          <button type="button" class="primary" disabled={!dirty} onclick={save}>Save</button>
          <button type="button" disabled={!dirty || draft.is_new} onclick={() => selected && select(selected)}>Revert</button>
        </div>
      {:else if builtin}
        <h3>{builtin.name}</h3>
        <p class="hint">Built-in material (read-only)</p>
        <dl class="grid">
          {#if 'Dielectric' in builtin.properties}
            <dt>er</dt><dd>{formatG(builtin.properties.Dielectric.er)}</dd>
            <dt>tan d</dt><dd>{formatG(builtin.properties.Dielectric.tand)}</dd>
            <dt>Given at</dt><dd>{builtin.freq_hz ? `${formatG(builtin.freq_hz / 1e9)} GHz` : 'any frequency'}</dd>
          {:else if 'Conductor' in builtin.properties}
            <dt>Conductivity</dt><dd>{formatG(builtin.properties.Conductor.sigma / 1e6)} MS/m</dd>
            <dt>Permeability</dt><dd>{D.permeabilityText(builtin.properties.Conductor.mu)}</dd>
          {:else}
            <dt>Model</dt><dd>{D.summary(builtin)}</dd>
          {/if}
          <dt>Source</dt><dd>{builtin.source}</dd>
        </dl>
        {#if materialClass(builtin) === 'dielectric'}<MaterialPreview material={builtin} {fHz} />{/if}
        <div class="buttons">
          <button type="button" onclick={() => go({ kind: 'duplicate', id: builtin.id })}>Duplicate to edit</button>
        </div>
      {:else}
        <p class="hint">Pick a material on the left, or make a new one.</p>
      {/if}
    </div>
  </div>

  {#if question}
    <dialog
      class="ask"
      aria-label={question.title}
      use:ask
      oncancel={(e) => {
        e.preventDefault();
        confirm = undefined;
      }}
    >
      <h3>{question.title}</h3>
      <p>{question.text}</p>
      <div class="answers">
        <button type="button" onclick={confirmYes}>{question.yes}</button>
        <button type="button" onclick={() => (confirm = undefined)}>Cancel</button>
      </div>
    </dialog>
  {/if}

  <footer>
    <button type="button" title="Add the materials of an exported file" onclick={() => fileInput?.click()}>Import…</button>
    <input bind:this={fileInput} type="file" accept=".json,application/json" hidden onchange={importFile} />
    <button type="button" title="Download all own materials as a file" disabled={own.length === 0} onclick={exportFile}>Export…</button>
    {#if message}<span class:error={message.error} class:hint={!message.error}>{message.text}</span>{/if}
    <span class="spacer"></span>
    <button type="button" onclick={() => !confirm && go({ kind: 'close' })}>Close</button>
  </footer>
</dialog>

<style>
  dialog {
    width: min(900px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    padding: 16px 18px;
    background: var(--panel);
    color: inherit;
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.35);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.45);
  }
  h2 {
    margin: 0 0 10px;
    font-size: 1.15rem;
  }
  h3 {
    margin: 0 0 8px;
    font-size: 1rem;
  }
  /* the tabs of the main window */
  .tabs {
    display: flex;
    column-gap: 22px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 10px;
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
    border-bottom-color: var(--border);
  }
  .tab.active,
  .tab.active:enabled:hover {
    border-bottom-color: var(--accent);
    color: var(--text);
    font-weight: 600;
  }
  .body {
    display: flex;
    gap: 16px;
    min-height: 500px;
  }
  .list {
    flex: 0 0 290px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 16px;
    border-right: 1px solid var(--border);
  }
  .search {
    display: flex;
    gap: 6px;
  }
  .search input {
    flex: 1;
    min-width: 0;
  }
  .entries {
    flex: 1;
    max-height: 420px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .entries > * {
    flex: none;
  }
  .entries button {
    text-align: left;
    background: none;
    border: none;
    padding: 3px 8px;
    border-radius: 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .entries button:hover {
    background: var(--hover);
  }
  .entries button.selected {
    font-weight: 600;
    background: var(--hover);
  }
  /* built-in materials are marked; own ones are not */
  .tag {
    margin-left: 8px;
    font-size: 0.82em;
    font-weight: normal;
    color: var(--muted);
  }
  .none,
  .hint {
    color: var(--muted);
  }
  /* long tables and the preview scroll; the dialog keeps its size */
  .editor {
    flex: 1;
    min-width: 0;
    max-height: 500px;
    overflow-y: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 6px 8px;
    align-items: center;
    margin: 0;
  }
  .grid .error {
    grid-column: 2;
  }
  .grid input:not(.num),
  textarea {
    width: 100%;
    max-width: 320px;
    box-sizing: border-box;
  }
  .num {
    width: 110px;
  }
  dd {
    margin: 0;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .error {
    color: var(--error, #d04040);
  }
  dialog.ask {
    width: min(380px, calc(100vw - 48px));
    padding: 14px 16px;
  }
  .ask p {
    margin: 0 0 12px;
  }
  .answers {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  footer {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .spacer {
    flex: 1;
  }
</style>
