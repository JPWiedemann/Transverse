<script lang="ts">
  import { shownRow } from '../lib/results';
  import type { AnalysisResult } from '../lib/types';
  import type { UnitSystem } from '../lib/units';

  let { result, units }: { result: AnalysisResult; units: UnitSystem } = $props();

  const sheet = $derived(result.summary.sheet);
</script>

<h2>{sheet.title}</h2>
<div class="description">
  {#each sheet.description as line}
    <p>{line}</p>
  {/each}
</div>

<div class="cards">
  {#each sheet.cards as card}
    {@const row = shownRow(card, units)}
    <div class="card"><span>{card.label}</span><strong>{row.cells[0]} <small>{row.unit}</small></strong></div>
  {/each}
</div>

{#each sheet.warnings as warning}
  <p class="warning">{warning}</p>
{/each}

{#each sheet.tables as table}
  <section class="sheet-table">
    <h3>{table.title}</h3>
    <div class="scroll">
      <table>
        {#if table.columns.length}
          <thead>
            <tr>
              <td></td>
              {#each table.columns as column}
                <th scope="col">{column}</th>
              {/each}
              <td></td>
            </tr>
          </thead>
        {/if}
        <tbody>
          {#each table.rows as r}
            {@const row = shownRow(r, units)}
            <tr>
              <th scope="row" style:padding-left="{6 + 16 * r.indent}px">{r.label}</th>
              {#each row.cells as cell}
                <td class="value" class:text={/\p{L}/u.test(cell)}>{cell}</td>
              {/each}
              <td class="unit">{row.unit}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#each table.notes as note}
      <p class="note">{note}</p>
    {/each}
  </section>
{/each}

<details>
  <summary>Text report</summary>
  <button class="copy" onclick={() => navigator.clipboard?.writeText(result.summary.report)}>Copy report</button>
  <pre class="report">{result.summary.report}</pre>
</details>

<style>
  h2 {
    margin: 0 0 4px;
    font-size: 18px;
  }
  .description {
    margin-bottom: 12px;
    color: var(--muted);
  }
  .description p {
    margin: 0;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 10px;
    margin-bottom: 12px;
  }
  .card,
  .sheet-table {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .card {
    padding: 8px 14px;
    display: flex;
    flex-direction: column;
  }
  .card span {
    color: var(--muted);
    font-size: 12px;
  }
  .card strong {
    font-size: 20px;
    font-variant-numeric: tabular-nums;
  }
  .card small {
    color: var(--muted);
    font-size: 14px;
    font-weight: normal;
  }
  .warning {
    border: 1px solid var(--danger);
    border-radius: 8px;
    padding: 8px 14px;
    color: var(--danger);
  }
  .sheet-table {
    max-width: 46rem;
    margin-bottom: 10px;
    padding: 10px 12px;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 15px;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  tbody tr:nth-child(odd) {
    background: color-mix(in srgb, var(--border) 28%, transparent);
  }
  th,
  td {
    padding: 3px 6px;
    vertical-align: baseline;
  }
  tbody th {
    text-align: left;
    font-weight: normal;
  }
  thead th {
    color: var(--muted);
    font-size: 12px;
    font-weight: normal;
    text-align: right;
  }
  .value {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .value.text {
    text-align: left;
  }
  .unit {
    color: var(--muted);
    width: 4.5rem;
    white-space: nowrap;
  }
  .note {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
  details {
    margin-top: 12px;
  }
  summary {
    cursor: pointer;
  }
  .copy {
    margin-top: 8px;
  }
  .report {
    margin: 8px 0 0;
    font-family: var(--mono);
    font-size: 13px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px;
    overflow-x: auto;
  }
</style>
