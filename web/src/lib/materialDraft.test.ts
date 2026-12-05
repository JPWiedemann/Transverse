import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../pkg/transverse_wasm.js';
import * as D from './materialDraft';
import type { Material } from './types';

// the draft logic is the Rust one (its own tests cover the details); here: that the calls fit together
beforeAll(() => {
  initSync({ module: readFileSync(new URL('../../pkg/transverse_wasm_bg.wasm', import.meta.url)) });
});

const own = (id: string, name: string, er: number): Material => ({ id, name, properties: { Dielectric: { er, tand: 0.01 } }, freq_hz: null, source: '' });

describe('material drafts', () => {
  it('round-trip every model and report the field of an error', () => {
    const models: Material[] = [
      { ...own('user:3', 'A', 3.4), freq_hz: 2.4e9, source: 'measured' },
      { id: 'user:3', name: 'A', properties: { Debye: { eps_inf: 3.2, poles: [{ delta: 0.4, f: 2e8 }] } }, freq_hz: null, source: '' },
      { id: 'user:3', name: 'A', properties: { Table: [{ f: 1e9, er: 3.6, tand: 0.01 }, { f: 1e10, er: 3.5, tand: 0.012 }] }, freq_hz: null, source: '' },
    ];
    for (const m of models) expect(D.toMaterial(D.draftOf(m), [m])).toEqual(m);
    const d = D.draftOf(models[0]!);
    expect([d.model, d.freq, d.freq_unit]).toEqual(['Wideband', '2.4', 'GHz']);
    const e = D.toMaterial({ ...d, er: 'abc' }, []);
    expect(D.isDraftError(e) && e.field).toBe('er');
    const t = D.draftOf(models[2]!);
    t.rows[1]![1] = 'x';
    expect(D.toMaterial(t, [])).toEqual({ field: 'rows', message: "row 2: 'x' is not a number" });
    const c = D.newDraft('user:4', 'conductor');
    expect(c.sigma).toBe('58');
    expect(D.toMaterial({ ...c, name: 'Plated copper' }, [])).toMatchObject({ properties: { Conductor: { sigma: 5.8e7 } } });
  });

  it('enter Djordjevic-Sarkar both ways, paste rows, preview', () => {
    const d = D.draftOf({ ...own('user:1', 'A', 3.66), freq_hz: 1e10 });
    const p = D.setEntry(d, 'Parameters');
    expect(p.entry).toBe('Parameters');
    expect(Number(p.eps_inf)).toBeCloseTo(D.derived(d)!.eps_inf, 4);
    const { draft, note } = D.pasteRows({ ...d, model: 'Table' }, 'f;Dk;Df\n1;3,6;0,01\n10;3,5;0,012');
    expect(draft.rows).toEqual([['1', '3.6', '0.01'], ['10', '3.5', '0.012']]);
    expect(note).toBe('Pasted 2 rows (header skipped).');
    const m = D.draftPreview(draft)!;
    expect(D.summary(m)).toBe('table, 2 rows, 1 GHz to 10 GHz');
    expect(D.curves(m)!.table).toEqual([1e9, 1e10]);
    expect(D.notes(m, 2e10)[0]).toContain('outside the table');
  });

  it('keep names unique, duplicate and import', () => {
    const list = [own('user:1', 'Prepreg A', 3.4)];
    const clash = D.toMaterial({ ...D.newDraft('user:2', 'dielectric'), name: 'prepreg a' }, list);
    expect(D.isDraftError(clash) && clash.field).toBe('name');
    expect(D.nextId(list)).toBe('user:2');
    expect(D.duplicate(list[0]!, list).name).toBe('Prepreg A (copy)');
    const r = D.importText(D.exportText([own('user:7', 'Prepreg A', 3.5), own('user:8', 'Broken', 0.2)]), list);
    expect(r.added.map((m) => [m.id, m.name])).toEqual([['user:2', 'Prepreg A (2)']]);
    expect(r.skipped.length).toBe(1);
    expect(() => D.importText('{}', list)).toThrow();
  });
});
