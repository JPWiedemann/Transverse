<script lang="ts">
  // The preview of a dielectric in the material dialog: er and tan d over log frequency, the analysis frequency
  // marked, the values at the frequency under the pointer and the notes on its model. The same as the desktop app's (materials_dialog/preview.rs).
  import { curves, notes } from '../lib/materialDraft';
  import { materialValuesAt } from '../lib/meta';
  import type { Material } from '../lib/types';
  import { formatG } from '../lib/units';

  interface Props {
    /** the material shown; null when the draft is not valid */
    material: Material | null;
    /** the analysis frequency of the form [Hz] */
    fHz: number | undefined;
  }
  let { material, fHz }: Props = $props();

  const W = 520;
  const H = 92;
  const PAD = { left: 48, right: 10, top: 6, bottom: 6 };
  const AXIS = 18;

  const c = $derived(material ? curves(material) : null);
  const x = $derived(c ? c.f.map((f) => Math.log10(f)) : []);
  const range = $derived<[number, number]>([x[0] ?? 6, x[x.length - 1] ?? 11]);
  const sx = (v: number) => PAD.left + ((v - range[0]) / (range[1] - range[0])) * (W - PAD.left - PAD.right);
  const decades = $derived(
    Array.from({ length: Math.floor(range[1]) - Math.ceil(range[0]) + 1 }, (_, k) => Math.ceil(range[0]) + k),
  );

  /** A frequency in its unit, to three digits: "1 MHz", "2.45 GHz", ... */
  function freqLabel(f: number): string {
    const [u, s] = ([['THz', 1e12], ['GHz', 1e9], ['MHz', 1e6], ['kHz', 1e3]] as const).find(([, s]) => f >= s) ?? ['Hz', 1];
    return `${formatG(Number((f / s).toPrecision(3)))} ${u}`;
  }

  /** A value of curve `index` (0 er, 1 tan d) as the texts show it. */
  const valueLabel = (index: number, v: number) =>
    index === 0 ? `er ${formatG(Math.round(v * 1e4) / 1e4)}` : `tan d ${formatG(Math.round(v * 1e6) / 1e6)}`;

  /** the plot under the pointer and the log frequency there */
  let hover = $state<{ index: number; lx: number } | null>(null);

  function onMove(e: PointerEvent, index: number) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const vx = ((e.clientX - r.left) / r.width) * W;
    const lx = range[0] + ((vx - PAD.left) / (W - PAD.left - PAD.right)) * (range[1] - range[0]);
    hover = vx < PAD.left || vx > W - PAD.right ? null : { index, lx: Math.min(Math.max(lx, range[0]), range[1]) };
  }

  /** the material's own values (er, tan d) at the hovered frequency */
  const hoverValues = $derived(material && hover ? materialValuesAt(material, 10 ** hover.lx) : undefined);

  /** where plot `index` marks the hovered frequency on its curve */
  function hovered(index: number) {
    const v = hover?.index === index ? hoverValues?.[index] : undefined;
    return v === undefined ? null : { lx: hover!.lx, v };
  }

  function scale(values: number[]) {
    const min = Math.min(...values);
    const max = Math.max(...values);
    // a flat curve gets a little room
    const pad = Math.max((max - min) * 0.1, Math.abs(max) * 0.01, 1e-6);
    const [lo, hi] = [min - pad, max + pad];
    const sy = (v: number) => PAD.top + (1 - (v - lo) / (hi - lo)) * (H - PAD.top - PAD.bottom);
    return { lo, hi, sy };
  }

  const path = (values: number[], sy: (v: number) => number) =>
    values.map((v, i) => `${i === 0 ? 'M' : 'L'}${sx(x[i]!).toFixed(1)},${sy(v).toFixed(1)}`).join('');

  const at = $derived(material && fHz ? materialValuesAt(material, fHz) : undefined);
  const said = $derived(material ? notes(material, fHz) : []);
</script>

{#snippet plot(name: string, index: number, values: number[], cls: string, last: boolean)}
  {@const s = scale(values)}
  {@const h = hovered(index)}
  <svg
    viewBox="0 0 {W} {H + (last ? AXIS : 0)}"
    role="img"
    aria-label="{name} over frequency"
    onpointermove={(e) => onMove(e, index)}
    onpointerleave={() => (hover = null)}
  >
    <rect x={PAD.left} y={PAD.top} width={W - PAD.left - PAD.right} height={H - PAD.top - PAD.bottom} class="frame" />
    {#each decades as k (k)}
      <line x1={sx(k)} x2={sx(k)} y1={PAD.top} y2={H - PAD.bottom} class="grid" />
      {#if last}<text x={sx(k)} y={H + 12} class="tick" text-anchor="middle">{freqLabel(10 ** k)}</text>{/if}
    {/each}
    <text x={PAD.left - 6} y={PAD.top + 9} class="tick" text-anchor="end">{formatG(Number(s.hi.toPrecision(3)))}</text>
    <text x={PAD.left - 6} y={H - PAD.bottom} class="tick" text-anchor="end">{formatG(Number(s.lo.toPrecision(3)))}</text>
    <text x={4} y={H / 2 + 4} class="name">{name}</text>
    <path d={path(values, s.sy)} class="curve {cls}" />
    {#if fHz && Math.log10(fHz) >= range[0] && Math.log10(fHz) <= range[1]}
      <line x1={sx(Math.log10(fHz))} x2={sx(Math.log10(fHz))} y1={PAD.top} y2={H - PAD.bottom} class="marker" />
    {/if}
    {#if h}
      <line x1={sx(h.lx)} x2={sx(h.lx)} y1={PAD.top} y2={H - PAD.bottom} class="hover" />
      <circle cx={sx(h.lx)} cy={s.sy(h.v)} r="3" class="dot {cls}" />
    {/if}
  </svg>
{/snippet}

<div class="preview">
  {#if c}
    <p>
      {#if at && at.length === 2 && fHz}
        At the analysis frequency ({formatG(fHz / 1e9)} GHz): {valueLabel(0, at[0]!)}, {valueLabel(1, at[1]!)}
      {:else}
        Preview
      {/if}
    </p>
    <!-- a line of its own, always there, so the plots do not move when the pointer enters them -->
    {#if hover && hoverValues && hoverValues.length === 2}
      <p>At the hovered frequency ({freqLabel(10 ** hover.lx)}): {valueLabel(0, hoverValues[0]!)}, {valueLabel(1, hoverValues[1]!)}</p>
    {:else}
      <p class="hint">Point at a plot to read off its values.</p>
    {/if}
    {@render plot('er', 0, c.er, 'er', false)}
    {@render plot('tan d', 1, c.tand, 'tand', true)}
    {#each said as note (note)}<p class="warn">{note}</p>{/each}
  {:else}
    <p class="hint">Preview: enter valid values to see the curves.</p>
  {/if}
</div>

<style>
  .preview {
    margin-top: 10px;
  }
  p {
    margin: 0 0 4px;
  }
  svg {
    display: block;
    width: 100%;
    max-width: 520px;
    height: auto;
  }
  .frame {
    fill: var(--field);
    stroke: var(--border);
  }
  .grid {
    stroke: var(--border);
    stroke-width: 0.6;
  }
  .tick,
  .name {
    font-size: 10px;
    fill: var(--muted);
  }
  .name {
    fill: var(--text);
  }
  .curve {
    fill: none;
    stroke-width: 2;
  }
  .er {
    stroke: var(--c-conductor);
  }
  .tand {
    stroke: var(--c-dielectric);
  }
  .marker {
    stroke: gray;
    stroke-dasharray: 3 4;
  }
  .hover {
    stroke: var(--muted);
    stroke-width: 0.6;
  }
  .dot.er {
    fill: var(--c-conductor);
  }
  .dot.tand {
    fill: var(--c-dielectric);
  }
  .hint {
    color: var(--muted);
  }
  .warn {
    color: var(--warn);
  }
</style>
