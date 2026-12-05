import { describe, expect, it } from 'vitest';
import { draftOf, duplicate, exportText, freeName, importText, isDraftError, nameClash, newDraft, nextId, toMaterial, type Check } from './materialDraft';
import type { Material } from './types';

const library: Material[] = [
  { id: 'ro4350b', name: 'Rogers RO4350B', properties: { Dielectric: { er: 3.66, tand: 0.0037 } }, freq_hz: 1e10, source: 'datasheet' },
];
const own = (id: string, name: string, er: number): Material => ({ id, name, properties: { Dielectric: { er, tand: 0.01 } }, freq_hz: null, source: '' });
// the solver's rules, as far as the tests need them
const check: Check = (m) => ('Dielectric' in m.properties && m.properties.Dielectric.er < 1 ? 'er must be at least 1' : m.freq_hz !== null && m.freq_hz <= 0 ? 'the frequency must be above 0' : undefined);

describe('material drafts', () => {
  it('round-trip and report the field of an error', () => {
    const m: Material = { ...own('user:3', 'House prepreg', 3.4), freq_hz: 2.4e9, source: 'measured' };
    const d = draftOf(m);
    expect([d.freq, d.freqUnit]).toEqual(['2.4', 'GHz']);
    expect(toMaterial(d, [m], library, check)).toEqual(m);
    const field = (x: ReturnType<typeof toMaterial>) => (isDraftError(x) ? x.field : 'ok');
    expect(field(toMaterial({ ...d, er: 'abc' }, [], library, check))).toBe('er');
    expect(field(toMaterial({ ...d, er: '0.5' }, [], library, check))).toBe('er');
    expect(field(toMaterial({ ...d, freq: '0' }, [], library, check))).toBe('freq');
    expect(field(toMaterial({ ...d, name: ' ' }, [], library, check))).toBe('name');
    const constant = toMaterial({ ...d, freq: ' ' }, [], library, check);
    expect(!isDraftError(constant) && constant.freq_hz).toBe(null);
    const c = newDraft('user:4', 'conductor');
    expect(c.sigma).toBe('58');
    expect(toMaterial({ ...c, name: 'Plated copper' }, [], library, check)).toMatchObject({ properties: { Conductor: { sigma: 5.8e7 } } });
  });

  it('keep names unique and apart from the library', () => {
    const list = [own('user:1', 'Prepreg A', 3.4)];
    expect(nameClash('prepreg a ', 'user:2', list, library)).toBeDefined();
    expect(nameClash('Prepreg A', 'user:1', list, library)).toBeUndefined();
    expect(nameClash('rogers ro4350b', 'user:2', list, library)).toContain('built-in');
    expect(freeName('Prepreg A', list, library)).toBe('Prepreg A (2)');
    expect([nextId(list), nextId([])]).toEqual(['user:2', 'user:1']);
    const copy = duplicate(library[0]!, list, library);
    expect([copy.id, copy.name, copy.isNew, copy.freq, copy.freqUnit]).toEqual(['user:2', 'Rogers RO4350B (copy)', true, '10', 'GHz']);
  });

  it('import gives new ids, renames clashes and skips bad entries', () => {
    const list = [own('user:1', 'Prepreg A', 3.4)];
    const text = exportText([own('user:1', 'Prepreg A', 3.5), own('user:9', 'Core B', 3.7), own('user:2', 'Broken', 0.2)]);
    const r = importText(text, list, library, check);
    expect(r.added.map((m) => [m.id, m.name])).toEqual([['user:2', 'Prepreg A (2)'], ['user:3', 'Core B']]);
    expect(r.renamed).toEqual([['Prepreg A', 'Prepreg A (2)']]);
    expect(r.skipped.length).toBe(1);
    expect(() => importText('{}', list, library, check)).toThrow('not a material file');
    expect(() => importText('nope', list, library, check)).toThrow('not a material file');
  });
});
