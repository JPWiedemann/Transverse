import { describe, expect, it } from 'vitest';
import { CUSTOM, FormError, atFrequency, fieldsUsing, materialLabel, ownMaterialsChanged, typedProperties, changeUnit, controlSet, applyPreset, frequencyText, isLocked, isVisible, loadSaved, newForm, pickMaterial, refreshMaterials, toParams, toSaved, type Materials } from './form';
import type { Material, ParamSet, ParamSpec } from './types';

const specs: ParamSpec[] = [
  { key: 'w', label: 'Trace width w', group: 'G', kind: { Length: { default_mm: 0.3605, unit: 'mm', lambda: false } }, visible_when: [] },
  { key: 'dmin', label: 'Min. cell', group: 'G', kind: { Length: { default_mm: 0.002, unit: 'µm', lambda: true } }, visible_when: [[{ key: 'mode', value: 1 }]] },
  { key: 'f', label: 'Frequency', group: 'G', kind: { Frequency: { default_hz: 1e9, unit: 'GHz' } }, visible_when: [] },
  { key: 'sigma', label: 'Conductivity', group: 'G', kind: { Number: { default: 5.8e7, unit: 'MS/m', scale: 1e6 } }, visible_when: [] },
  { key: 'plane', label: 'Plane', group: 'G', kind: { Bool: true }, visible_when: [] },
  { key: 'mode', label: 'Mode', group: 'G', kind: { Choice: [['auto', 'manual'], 0] }, visible_when: [] },
];
const noMats: Materials = { library: [], own: [], valuesAt: () => [] };
const defaults: ParamSet = { w: 0.3605, dmin: 0.002, f: 1e9, sigma: 5.8e7, plane: true, mode: 0 };
// a made-up wavelength that depends on f, like the real one
const wl = (s: ParamSet) => (typeof s.f === 'number' ? 3e11 / s.f : undefined);

describe('form', () => {
  it('shows defaults in their display units and converts back', () => {
    const f = newForm(specs, defaults, wl);
    expect(f.w).toEqual({ kind: 'quantity', text: '0.3605', unit: 'mm' });
    expect(f.dmin).toEqual({ kind: 'quantity', text: '2', unit: 'µm' });
    expect(f.sigma).toEqual({ kind: 'quantity', text: '58', unit: 'MS/m' });
    const p = toParams(specs, defaults, f, wl);
    expect(p.w).toBeCloseTo(0.3605, 12);
    expect(p.dmin).toBeCloseTo(0.002, 12);
    expect(p.sigma).toBeCloseTo(5.8e7, 3);
    expect(p.plane).toBe(true);
  });

  it('reports the offending field', () => {
    const f = newForm(specs, defaults, wl);
    f.w = { kind: 'quantity', text: 'abc', unit: 'mm' };
    expect(() => toParams(specs, defaults, f, wl)).toThrowError(FormError);
    expect(() => toParams(specs, defaults, f, wl)).toThrowError("Trace width w: 'abc' is not a number");
  });

  it('converts a changed unit and keeps unparsable text', () => {
    let f = newForm(specs, defaults, wl);
    f = changeUnit(specs, defaults, f, 'w', 'mil', wl);
    expect(f.w).toEqual({ kind: 'quantity', text: '14.1929', unit: 'mil' });
    f.w = { kind: 'quantity', text: 'x', unit: 'mil' };
    f = changeUnit(specs, defaults, f, 'w', 'in', wl);
    expect(f.w).toEqual({ kind: 'quantity', text: 'x', unit: 'in' });
  });

  it('sizes in λ follow the frequency', () => {
    let f = newForm(specs, defaults, wl);
    f = changeUnit(specs, defaults, f, 'dmin', 'λ', wl);
    const p = toParams(specs, defaults, f, wl);
    // the text keeps six significant digits
    expect(Math.abs((p.dmin as number) / 0.002 - 1)).toBeLessThan(1e-5);
    f.f = { kind: 'quantity', text: '2', unit: 'GHz' };
    // the same text in λ is now half as long
    expect((toParams(specs, defaults, f, wl).dmin as number) / (p.dmin as number)).toBeCloseTo(0.5, 12);
  });

  it('shows fields by flags and choices, in alternatives', () => {
    const f = newForm(specs, defaults, wl);
    const dmin = specs[1]!.visible_when;
    expect(isVisible(dmin, controlSet(defaults, f))).toBe(false);
    f.mode = { kind: 'choice', index: 1 };
    expect(isVisible(dmin, controlSet(defaults, f))).toBe(true);
    expect(isVisible([], controlSet(defaults, f))).toBe(true);
    const either = [[{ key: 'mode', value: 0 }], [{ key: 'plane', value: 1 }, { key: 'mode', value: 1 }]];
    expect(isVisible(either, { mode: 1, plane: true })).toBe(true);
    expect(isVisible(either, { mode: 1, plane: false })).toBe(false);
  });

  it('can require a quantity to differ from zero, also while other text is unfinished', () => {
    const f = newForm(specs, defaults, wl);
    const key = specs.find((s) => 'Length' in s.kind)!.key;
    const nonzero = [[{ key, value: 0, not: true }]];
    const shown = (text: string) => {
      f[key] = { kind: 'quantity', text, unit: 'mm' };
      return isVisible(nonzero, controlSet({ ...defaults, [key]: 0.018 }, f));
    };
    expect(shown('0')).toBe(false);
    expect(shown('0,0')).toBe(false);
    expect(shown('18')).toBe(true);
    expect(shown('')).toBe(true);
    expect(shown('abc')).toBe(true);
    // a field whose default is zero: a typed number other than zero counts as typed
    const fromZero = (text: string) => {
      f[key] = { kind: 'quantity', text, unit: 'mm' };
      return isVisible(nonzero, controlSet({ ...defaults, [key]: 0 }, f));
    };
    expect([fromZero('50'), fromZero('0'), fromZero('abc')]).toEqual([true, false, false]);
  });

  it('does not let a hidden field block, and presets keep the other fields', () => {
    const f = newForm(specs, defaults, wl);
    f.dmin = { kind: 'quantity', text: 'abc', unit: 'µm' };
    // hidden in the automatic mode: the default is used, the text stays
    expect(toParams(specs, defaults, f, wl).dmin).toBe(defaults.dmin);
    const manual = applyPreset(f, { id: 'm', label: 'Manual', values: [['mode', 1], ['plane', false], ['nope', true]] });
    expect(manual.mode).toEqual({ kind: 'choice', index: 1 });
    expect(manual.plane).toEqual({ kind: 'flag', value: false });
    expect(manual.dmin).toEqual(f.dmin);
    expect(manual.nope).toBeUndefined();
    expect(() => toParams(specs, defaults, manual, wl)).toThrow('not a number');
  });

  it('saves and restores, ignoring invalid entries', () => {
    const f = newForm(specs, defaults, wl);
    f.w = { kind: 'quantity', text: '0.5', unit: 'mil' };
    f.mode = { kind: 'choice', index: 1 };
    const g = loadSaved(specs, noMats, newForm(specs, defaults, wl), JSON.parse(JSON.stringify(toSaved(f))));
    expect(g).toEqual(f);
    const bad = loadSaved(specs, noMats, newForm(specs, defaults, wl), { w: { unit: 'parsec' }, mode: { choice: 7 }, sigma: { unit: 'S/m' } });
    expect(bad).toEqual(newForm(specs, defaults, wl));
    expect(loadSaved(specs, noMats, f, null)).toEqual(f);
  });

  describe('materials', () => {
    const mspecs: ParamSpec[] = [
      { key: 'mat', label: 'Material', group: 'G', kind: { Material: { class: 'dielectric', fields: ['er', 'tand'] } }, visible_when: [] },
      { key: 'er', label: 'er', group: 'G', kind: { Number: { default: 3.5, unit: '', scale: 1 } }, visible_when: [] },
      { key: 'tand', label: 'tan d', group: 'G', kind: { Number: { default: 0.02, unit: '', scale: 1 } }, visible_when: [] },
      { key: 'metal', label: 'Metal', group: 'G', kind: { Material: { class: 'conductor', fields: ['sigma'] } }, visible_when: [] },
      { key: 'sigma', label: 'Conductivity', group: 'G', kind: { Number: { default: 5.8e7, unit: 'MS/m', scale: 1e6 } }, visible_when: [] },
      { key: 'f', label: 'Frequency', group: 'G', kind: { Frequency: { default_hz: 1e9, unit: 'GHz' } }, visible_when: [] },
    ];
    const mdefaults: ParamSet = { mat: CUSTOM, er: 3.5, tand: 0.02, metal: CUSTOM, sigma: 5.8e7, f: 1e9 };
    // a made-up dielectric whose er is 3 + 1/f[GHz]; the stated values without a frequency
    const mats: Materials = {
      library: [
        { id: 'gold', name: 'Gold', properties: { Conductor: { sigma: 4.1e7 } }, freq_hz: null, source: 's' },
        { id: 'ro', name: 'RO', properties: { Dielectric: { er: 3.1, tand: 0.002 } }, freq_hz: 1e10, source: 's' },
      ],
      own: [],
      // own materials: their stated values
      valuesAt: (m, f) =>
        m.id === 'gold' ? [4.1e7] : m.id === 'ro' ? [f === undefined ? 3.1 : 3 + 1e9 / f, 0.002] : 'Dielectric' in m.properties ? [m.properties.Dielectric.er, m.properties.Dielectric.tand] : 'Conductor' in m.properties ? [m.properties.Conductor.sigma] : [],
    };
    const none = () => undefined;
    const q = (text: string) => ({ kind: 'quantity', text, unit: '' });
    const setF = (f: ReturnType<typeof newForm>, text: string) => ({ ...f, f: { kind: 'quantity' as const, text, unit: 'GHz' } });

    it('fills and locks the fields with the values at the typed frequency, and custom keeps them', () => {
      let f = newForm(mspecs, mdefaults, none);
      expect(f.mat).toEqual({ kind: 'material', id: CUSTOM });
      expect(isLocked(mspecs, mats, f, 'er')).toBe(false);
      f = pickMaterial(mspecs, mats, f, 'mat', 'ro');
      f = pickMaterial(mspecs, mats, f, 'metal', 'gold');
      expect(f.er).toEqual({ kind: 'quantity', text: '4.00', unit: '' });
      expect(f.tand).toEqual({ kind: 'quantity', text: '0.00200', unit: '' });
      expect(f.sigma).toEqual({ kind: 'quantity', text: '41', unit: 'MS/m' });
      expect(isLocked(mspecs, mats, f, 'er') && isLocked(mspecs, mats, f, 'tand') && isLocked(mspecs, mats, f, 'sigma')).toBe(true);
      expect([atFrequency(mspecs, mats, f, 'er'), atFrequency(mspecs, mats, f, 'sigma')]).toEqual([true, false]);
      expect(frequencyText(mspecs, f)).toBe('1 GHz');
      const p = toParams(mspecs, mdefaults, f, none);
      expect([p.mat, p.er, p.sigma]).toEqual(['ro', 4, 4.1e7]);
      // another frequency moves the values; one that is no number shows the stated ones
      f = refreshMaterials(mspecs, mats, setF(f, '2'));
      expect(f.er).toEqual({ kind: 'quantity', text: '3.50', unit: '' });
      expect(frequencyText(mspecs, f)).toBe('2 GHz');
      expect(frequencyText(mspecs, setF(f, 'abc'))).toBeUndefined();
      f = pickMaterial(mspecs, mats, f, 'mat', CUSTOM);
      expect(isLocked(mspecs, mats, f, 'er')).toBe(false);
      expect(f.er).toEqual({ kind: 'quantity', text: '3.50', unit: '' });
      // custom values do not follow the frequency
      expect(refreshMaterials(mspecs, mats, setF(f, '4')).er).toEqual(f.er);
      // wrong class and unknown ids change nothing
      expect(pickMaterial(mspecs, mats, f, 'mat', 'gold')).toBe(f);
      expect(pickMaterial(mspecs, mats, f, 'mat', 'nope')).toBe(f);
      expect(pickMaterial(mspecs, mats, f, 'er', 'ro')).toBe(f);
    });

    it('loads saved materials with the current library values', () => {
      const f = pickMaterial(mspecs, mats, newForm(mspecs, mdefaults, none), 'mat', 'ro');
      const saved = JSON.parse(JSON.stringify(toSaved(f)));
      expect(saved.mat).toEqual({ material: 'ro' });
      saved.er = { value: '9' };
      expect(loadSaved(mspecs, mats, newForm(mspecs, mdefaults, none), saved)).toEqual(f);
      const stale = loadSaved(mspecs, mats, newForm(mspecs, mdefaults, none), { mat: { material: 'gone' }, metal: { material: 'ro' } });
      expect(stale).toEqual(newForm(mspecs, mdefaults, none));
    });

    it('picks own materials, sends them inline and falls back to custom when they are gone', () => {
      const own: Material = { id: 'user:1', name: 'House prepreg', properties: { Dielectric: { er: 3.4, tand: 0.004 } }, freq_hz: null, source: '' };
      const withOwn: Materials = { ...mats, own: [own] };
      let f = pickMaterial(mspecs, withOwn, newForm(mspecs, mdefaults, none), 'mat', 'user:1');
      expect([f.er, f.tand]).toEqual([q('3.40'), q('0.00400')]);
      expect(materialLabel(withOwn, 'user:1')).toBe('House prepreg');
      expect(fieldsUsing(mspecs, f, 'user:1')).toEqual(['Material (g)']);
      expect(toParams(mspecs, mdefaults, f, none, [own]).mat).toEqual(own);
      expect(toParams(mspecs, mdefaults, f, none).mat).toBe('user:1');
      // an edit shows at once; deleted: custom with the values shown
      const changed = { ...own, properties: { Dielectric: { er: 3.3, tand: 0.004 } } };
      f = ownMaterialsChanged(mspecs, { ...mats, own: [changed] }, f);
      expect(f.er).toEqual(q('3.30'));
      f = ownMaterialsChanged(mspecs, mats, f);
      expect(f.mat).toEqual({ kind: 'material', id: CUSTOM });
      expect(f.er).toEqual(q('3.30'));
      expect(isLocked(mspecs, mats, f, 'er')).toBe(false);
    });

    it('takes the typed values as the properties of a new material', () => {
      const f = newForm(mspecs, mdefaults, none);
      expect(typedProperties(mspecs, f, 'mat')).toEqual({ Dielectric: { er: 3.5, tand: 0.02 } });
      expect(typedProperties(mspecs, f, 'metal')).toEqual({ Conductor: { sigma: 5.8e7 } });
      expect(typedProperties(mspecs, { ...f, er: { kind: 'quantity', text: 'x', unit: '' } }, 'mat')).toBeUndefined();
      expect(typedProperties(mspecs, f, 'er')).toBeUndefined();
    });
  });
});
