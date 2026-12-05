<script lang="ts">
  // The material dropdown of the form: a combobox whose text filters the materials of the field's class (the
  // fuzzy search of the wasm module, as in the desktop app; own and built-in materials together by name, the
  // built-in ones tagged). Closed it shows the
  // picked material; typing, the arrow keys, Enter and Escape work as in a search box with a list. Below the
  // materials: "Save as material…" (on Custom) and "Manage materials…", which open the material dialog.
  import { CUSTOM, isOwn } from '../lib/form';
  import type { Material, MaterialClass } from '../lib/types';
  import { formatG } from '../lib/units';

  /** Height of the open list [px]: about a dozen entries. */
  const MAX_HEIGHT = 320;

  interface Props {
    id: string;
    cls: MaterialClass;
    /** the picked material id */
    value: string;
    /** own and built-in materials */
    materials: Material[];
    search: (cls: MaterialClass, query: string) => { custom: boolean; ids: string[] };
    onPick: (id: string) => void;
    onAction: (action: 'save' | 'manage') => void;
  }
  let { id, cls, value, materials, search, onPick, onAction }: Props = $props();

  /** The entries below the materials. */
  const SAVE = '\u0000save';
  const MANAGE = '\u0000manage';

  let open = $state(false);
  let query = $state('');
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  /** where the floating list is drawn (fixed, so that the scrolling side panel does not clip it) */
  let place = $state('');

  /** Below the field, or above it when there is no room below; at least as wide as the field. */
  function placeList() {
    if (!input) return;
    const r = input.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const height = Math.min(MAX_HEIGHT, Math.max(below, r.top - 8));
    const vertical = below >= Math.min(MAX_HEIGHT, 160) ? `top: ${r.bottom + 2}px` : `bottom: ${window.innerHeight - r.top + 2}px`;
    const width = Math.max(r.width, 280);
    const left = Math.max(4, Math.min(r.left, window.innerWidth - width - 4));
    place = `${vertical}; left: ${left}px; width: ${width}px; max-height: ${height}px`;
  }

  // the field moves with the side panel: keep the list at it
  $effect(() => {
    if (!open) return;
    placeList();
    const move = () => placeList();
    window.addEventListener('scroll', move, true);
    window.addEventListener('resize', move);
    return () => {
      window.removeEventListener('scroll', move, true);
      window.removeEventListener('resize', move);
    };
  });

  const byId = (x: string) => materials.find((m) => m.id === x);
  const label = (x: string) => byId(x)?.name ?? 'Custom';
  /** the text of an entry of the list */
  function entry(x: string): string {
    if (x === SAVE) return 'Save as material…';
    if (x === MANAGE) return 'Manage materials…';
    return label(x);
  }
  /** whether an entry is a built-in material (tagged; own materials are not) */
  const builtIn = (x: string) => {
    const m = byId(x);
    return m !== undefined && !isOwn(m);
  };
  const listId = $derived(`${id}-list`);

  /** "Custom" (if it matches) and the matching materials, best first. */
  const options = $derived.by(() => {
    if (!open) return [];
    const found = search(cls, query);
    return [...(found.custom ? [CUSTOM] : []), ...found.ids, ...(value === CUSTOM ? [SAVE] : []), MANAGE];
  });

  /** Values, frequency and source of a material, for its tooltip. */
  function tip(x: string): string {
    if (x === SAVE) return 'A new own material with the values typed in the form';
    if (x === MANAGE) return 'Make, edit, import and export own materials';
    const m = byId(x);
    if (!m) return 'The values as typed';
    const p = m.properties;
    const values =
      'Dielectric' in p
        ? `er ${formatG(p.Dielectric.er)}, tan d ${formatG(p.Dielectric.tand)}`
        : `${formatG(p.Conductor.sigma / 1e6)} MS/m`;
    const at = m.freq_hz ? ` at ${formatG(m.freq_hz / 1e9)} GHz` : '';
    const own = isOwn(m) ? '\nOwn material' : '';
    return m.source ? `${values}${at}${own}\n${m.source}` : `${values}${at}${own}`;
  }

  function show() {
    if (open) return;
    open = true;
    query = '';
    active = 0;
  }

  function close() {
    open = false;
    query = '';
  }

  function pick(x: string | undefined) {
    close();
    // the dialog hands the focus back when it closes: it must not reopen this list
    if (x === SAVE || x === MANAGE) input?.blur();
    if (x === SAVE) onAction('save');
    else if (x === MANAGE) onAction('manage');
    else if (x !== undefined && x !== value) onPick(x);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) return show();
      const n = options.length;
      if (n > 0) active = (active + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
      document.getElementById(`${listId}-${active}`)?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (open) pick(options[active]);
      else show();
    } else if (e.key === 'Escape' && open) {
      e.preventDefault();
      close();
    }
  }
</script>

<div class="wide picker">
  <input
    bind:this={input}
    {id}
    type="text"
    role="combobox"
    autocomplete="off"
    spellcheck="false"
    aria-expanded={open}
    aria-controls={listId}
    aria-autocomplete="list"
    aria-activedescendant={open && options.length > 0 ? `${listId}-${active}` : undefined}
    title={open ? undefined : tip(value)}
    placeholder={open ? `${label(value)} (type to search)` : undefined}
    value={open ? query : label(value)}
    onfocus={show}
    onclick={show}
    onblur={close}
    oninput={(e) => {
      query = e.currentTarget.value;
      active = 0;
    }}
    onkeydown={onKey}
  />
  {#if open}
    <ul id={listId} role="listbox" aria-label="Materials" style={place}>
      {#each options as x, i (x)}
        <!-- mousedown would blur the input (and close the list) before the click; the keys are handled by the
             combobox input (aria-activedescendant), so the options need no key handler of their own -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{listId}-{i}"
          role="option"
          aria-selected={x === value}
          class:active={i === active}
          class:action={x === SAVE || x === MANAGE}
          class:first-action={x === (value === CUSTOM ? SAVE : MANAGE)}
          title={tip(x)}
          onmousedown={(e) => e.preventDefault()}
          onmouseenter={() => (active = i)}
          onclick={() => {
            pick(x);
            input?.blur();
          }}
        >
          {entry(x)}{#if builtIn(x)}<span class="tag">built-in</span>{/if}
        </li>
      {/each}
      {#if !options.some((x) => x !== SAVE && x !== MANAGE)}
        <li class="none">No match</li>
      {/if}
    </ul>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 0;
  }
  /* closed it looks like the other dropdowns */
  input {
    width: 100%;
    box-sizing: border-box;
    background: var(--button)
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='6'%3E%3Cpath d='M0 0h10L5 6z' fill='%237d879a'/%3E%3C/svg%3E")
      no-repeat right 8px center;
    padding: 0 24px 0 9px;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  input[aria-expanded='true'] {
    background-color: var(--field);
    cursor: text;
  }
  ul {
    position: fixed;
    z-index: 10;
    box-sizing: border-box;
    overflow-y: auto;
    /* scrolling to the end of the list must not scroll the side panel (which moves the list) */
    overscroll-behavior: contain;
    margin: 0;
    padding: 4px;
    list-style: none;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.25);
  }
  li {
    padding: 3px 8px;
    border-radius: 4px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  li.active {
    background: var(--hover);
  }
  li[aria-selected='true'] {
    font-weight: 600;
  }
  .tag {
    margin-left: 8px;
    font-size: 0.82em;
    font-weight: normal;
    color: var(--muted);
  }
  li.action {
    color: var(--muted);
  }
  li.first-action {
    border-top: 1px solid var(--border);
    margin-top: 4px;
    padding-top: 6px;
    border-radius: 0 0 4px 4px;
  }
  li.none {
    color: var(--muted);
    cursor: default;
  }
</style>
