import { describe, expect, it } from 'vitest';
import { CUSTOM, FormError, changeUnit, controlSet, applyPreset, isLocked, isVisible, loadSaved, newForm, pickMaterial, toParams, toSaved } from './form';
import type { Material, ParamSet, ParamSpec } from './types';

const specs: ParamSpec[] = [
  { key: 'w', label: 'Trace width w', group: 'G', kind: { Length: { default_mm: 0.3605, unit: 'mm', lambda: false } }, visible_when: [] },
  { key: 'dmin', label: 'Min. cell', group: 'G', kind: { Length: { default_mm: 0.002, unit: 'µm', lambda: true } }, visible_when: [[{ key: 'mode', value: 1 }]] },
  { key: 'f', label: 'Frequency', group: 'G', kind: { Frequency: { default_hz: 1e9, unit: 'GHz' } }, visible_when: [] },
  { key: 'sigma', label: 'Conductivity', group: 'G', kind: { Number: { default: 5.8e7, unit: 'MS/m', scale: 1e6 } }, visible_when: [] },
  { key: 'plane', label: 'Plane', group: 'G', kind: { Bool: true }, visible_when: [] },
  { key: 'mode', label: 'Mode', group: 'G', kind: { Choice: [['auto', 'manual'], 0] }, visible_when: [] },
];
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
    const g = loadSaved(specs, [], newForm(specs, defaults, wl), JSON.parse(JSON.stringify(toSaved(f))));
    expect(g).toEqual(f);
    const bad = loadSaved(specs, [], newForm(specs, defaults, wl), { w: { unit: 'parsec' }, mode: { choice: 7 }, sigma: { unit: 'S/m' } });
    expect(bad).toEqual(newForm(specs, defaults, wl));
    expect(loadSaved(specs, [], f, null)).toEqual(f);
  });

  describe('materials', () => {
    const mspecs: ParamSpec[] = [
      { key: 'mat', label: 'Material', group: 'G', kind: { Material: { class: 'dielectric', fields: ['er', 'tand'] } }, visible_when: [] },
      { key: 'er', label: 'er', group: 'G', kind: { Number: { default: 3.5, unit: '', scale: 1 } }, visible_when: [] },
      { key: 'tand', label: 'tan d', group: 'G', kind: { Number: { default: 0.02, unit: '', scale: 1 } }, visible_when: [] },
      { key: 'metal', label: 'Metal', group: 'G', kind: { Material: { class: 'conductor', fields: ['sigma'] } }, visible_when: [] },
      { key: 'sigma', label: 'Conductivity', group: 'G', kind: { Number: { default: 5.8e7, unit: 'MS/m', scale: 1e6 } }, visible_when: [] },
    ];
    const mdefaults: ParamSet = { mat: CUSTOM, er: 3.5, tand: 0.02, metal: CUSTOM, sigma: 5.8e7 };
    const library: Material[] = [
      { id: 'gold', name: 'Gold', properties: { Conductor: { sigma: 4.1e7 } }, freq_hz: null, source: 's' },
      { id: 'ro', name: 'RO', properties: { Dielectric: { er: 3.55, tand: 0.0027 } }, freq_hz: 1e10, source: 's' },
    ];
    const none = () => undefined;

    it('fills and locks the fields, and custom keeps the values', () => {
      let f = newForm(mspecs, mdefaults, none);
      expect(f.mat).toEqual({ kind: 'material', id: CUSTOM });
      expect(isLocked(mspecs, f, 'er')).toBe(false);
      f = pickMaterial(mspecs, library, f, 'mat', 'ro');
      f = pickMaterial(mspecs, library, f, 'metal', 'gold');
      expect(f.er).toEqual({ kind: 'quantity', text: '3.55', unit: '' });
      expect(f.sigma).toEqual({ kind: 'quantity', text: '41', unit: 'MS/m' });
      expect(isLocked(mspecs, f, 'er') && isLocked(mspecs, f, 'tand') && isLocked(mspecs, f, 'sigma')).toBe(true);
      const p = toParams(mspecs, mdefaults, f, none);
      expect([p.mat, p.er, p.sigma]).toEqual(['ro', 3.55, 4.1e7]);
      f = pickMaterial(mspecs, library, f, 'mat', CUSTOM);
      expect(isLocked(mspecs, f, 'er')).toBe(false);
      expect(f.er).toEqual({ kind: 'quantity', text: '3.55', unit: '' });
      // wrong class and unknown ids change nothing
      expect(pickMaterial(mspecs, library, f, 'mat', 'gold')).toBe(f);
      expect(pickMaterial(mspecs, library, f, 'mat', 'nope')).toBe(f);
      expect(pickMaterial(mspecs, library, f, 'er', 'ro')).toBe(f);
    });

    it('loads saved materials with the current library values', () => {
      const f = pickMaterial(mspecs, library, newForm(mspecs, mdefaults, none), 'mat', 'ro');
      const saved = JSON.parse(JSON.stringify(toSaved(f)));
      expect(saved.mat).toEqual({ material: 'ro' });
      saved.er = { value: '9' };
      expect(loadSaved(mspecs, library, newForm(mspecs, mdefaults, none), saved)).toEqual(f);
      const stale = loadSaved(mspecs, library, newForm(mspecs, mdefaults, none), { mat: { material: 'gone' }, metal: { material: 'ro' } });
      expect(stale).toEqual(newForm(mspecs, mdefaults, none));
    });
  });
});
