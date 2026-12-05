// Editable state of a parameter form generated from the ParamSpecs: text fields with unit
// dropdowns, flags and choices. Text is kept as typed so half-finished input is never lost;
// conversion to internal units (mm, Hz) happens in `toParams`. Port of transverse-gui/form.rs.

import type { Material, MaterialClass, ParamSet, ParamSpec, Preset, Visibility } from './types';
import { FREQ_UNITS, LAMBDA, LEN_UNITS, factor as unitFactor, formatG, formatSig, parseNumber } from './units';

export type FieldState =
  | { kind: 'quantity'; text: string; unit: string }
  | { kind: 'flag'; value: boolean }
  | { kind: 'choice'; index: number }
  /** the id of the picked material (CUSTOM: the values as typed) */
  | { kind: 'material'; id: string };

/** The material id of "the values as typed". */
export const CUSTOM = 'custom';

export type FormState = Record<string, FieldState>;

/** Returns the wavelength [mm] for a parameter set, if the line type has one. */
export type Wavelength = (set: ParamSet) => number | undefined;

export class FormError extends Error {
  constructor(
    readonly key: string,
    readonly label: string,
    message: string,
  ) {
    super(`${label}: ${message}`);
  }
}

export function unitOptions(spec: ParamSpec): string[] {
  const k = spec.kind;
  if ('Length' in k) return [...LEN_UNITS.map(([s]) => s), ...(k.Length.lambda ? [LAMBDA] : [])];
  if ('Frequency' in k) return FREQ_UNITS.map(([s]) => s);
  return [];
}

/** Initial display unit; the fixed unit label for plain numbers. */
export function defaultUnit(spec: ParamSpec): string {
  const k = spec.kind;
  if ('Length' in k) return k.Length.unit;
  if ('Frequency' in k) return k.Frequency.unit;
  if ('Number' in k) return k.Number.unit;
  return '';
}

/** Factor from the displayed unit to the internal one. */
function factor(spec: ParamSpec, unit: string, lambdaMm: number | undefined): number | undefined {
  const k = spec.kind;
  if ('Length' in k) return unitFactor(LEN_UNITS, unit, lambdaMm);
  if ('Frequency' in k) return unitFactor(FREQ_UNITS, unit, undefined);
  if ('Number' in k) return k.Number.scale;
  return undefined;
}

/** Show `set` in the fields, keeping each field's current display unit. */
export function setParams(
  specs: ParamSpec[],
  prev: FormState,
  set: ParamSet,
  wavelength: Wavelength,
): FormState {
  const lam = wavelength(set);
  const out: FormState = { ...prev };
  for (const spec of specs) {
    const v = set[spec.key];
    if (v === undefined) continue;
    const k = spec.kind;
    if ('Bool' in k && typeof v === 'boolean') {
      out[spec.key] = { kind: 'flag', value: v };
    } else if ('Choice' in k && typeof v === 'number') {
      out[spec.key] = { kind: 'choice', index: v };
    } else if ('Material' in k && typeof v === 'string') {
      out[spec.key] = { kind: 'material', id: v };
    } else if (typeof v === 'number') {
      const old = prev[spec.key];
      let unit = old?.kind === 'quantity' ? old.unit : defaultUnit(spec);
      let f = factor(spec, unit, lam);
      if (f === undefined) {
        // fall back to the default unit if a λ reference is unavailable
        unit = defaultUnit(spec);
        f = factor(spec, unit, lam) ?? 1;
      }
      out[spec.key] = { kind: 'quantity', text: formatG(v / f), unit };
    }
  }
  return out;
}

/** Form with the defaults in their default display units. */
export function newForm(specs: ParamSpec[], defaults: ParamSet, wavelength: Wavelength): FormState {
  return setParams(specs, {}, defaults, wavelength);
}

/** Flags and choices only (everything else at its default): enough to decide which controls are
 * shown while some text field holds unfinished input. */
export function controlSet(defaults: ParamSet, form: FormState): ParamSet {
  const set: ParamSet = { ...defaults };
  for (const [k, f] of Object.entries(form)) {
    if (f.kind === 'flag') set[k] = f.value;
    else if (f.kind === 'choice') set[k] = f.index;
    else if (f.kind === 'material') set[k] = f.id;
    // visibility conditions on a quantity only ask whether it is zero, which a number is or is not in every
    // unit: the typed number stands for the value
    else {
      const v = parseNumber(f.text);
      if (v !== undefined) set[k] = v;
    }
  }
  return set;
}

/** Whether something with this visibility applies to the values. */
export function isVisible(when: Visibility, set: ParamSet): boolean {
  const holds = (c: { key: string; value: number; not?: boolean }) => {
    const v = set[c.key];
    // conditions are on switches, choices and quantities only
    if (v === undefined || typeof v === 'string') return true;
    return (Number(v) === c.value) !== (c.not ?? false);
  };
  return when.length === 0 || when.some((all) => all.every(holds));
}

/** The form with the switches and choices of a preset; all other fields stay as they are. */
export function applyPreset(form: FormState, preset: Preset): FormState {
  const out: FormState = { ...form };
  for (const [key, value] of preset.values) {
    const cur = out[key];
    if (cur?.kind === 'flag' && typeof value === 'boolean') out[key] = { kind: 'flag', value };
    else if (cur?.kind === 'choice' && typeof value === 'number') out[key] = { kind: 'choice', index: value };
  }
  return out;
}

/** Parameters in internal units. Sizes given in λ refer to the wavelength computed from the
 * other fields. Throws a FormError for the first invalid field. A hidden field cannot hold anything up:
 * if its text is no number, it keeps its default (and its text). A material field of an own material (in `own`)
 * carries the whole material. */
export function toParams(
  specs: ParamSpec[],
  defaults: ParamSet,
  form: FormState,
  wavelength: Wavelength,
  own: Material[] = [],
): ParamSet {
  const set: ParamSet = { ...defaults };
  const controls = controlSet(defaults, form);
  for (const pass of [false, true]) {
    const lam = pass ? wavelength(set) : undefined;
    for (const spec of specs) {
      const state = form[spec.key];
      if (!state) continue;
      if (state.kind === 'flag') set[spec.key] = state.value;
      else if (state.kind === 'choice') set[spec.key] = state.index;
      else if (state.kind === 'material') set[spec.key] = own.find((m) => m.id === state.id) ?? state.id;
      else {
        if ((state.unit === LAMBDA) !== pass) continue;
        const v = parseNumber(state.text);
        const f = factor(spec, state.unit, lam);
        if (v !== undefined && f !== undefined) set[spec.key] = v * f;
        else if (isVisible(spec.visible_when, controls)) {
          const why = v === undefined ? `'${state.text.trim()}' is not a number` : 'no wavelength reference';
          throw new FormError(spec.key, spec.label, why);
        }
      }
    }
  }
  return set;
}

/** Switch the display unit of a field and convert the shown value (an unparsable text is kept). */
export function changeUnit(
  specs: ParamSpec[],
  defaults: ParamSet,
  form: FormState,
  key: string,
  newUnit: string,
  wavelength: Wavelength,
): FormState {
  const spec = specs.find((s) => s.key === key);
  const st = form[key];
  if (!spec || st?.kind !== 'quantity' || !unitOptions(spec).includes(newUnit)) return form;
  let lam: number | undefined;
  try {
    lam = wavelength(toParams(specs, defaults, form, wavelength));
  } catch {
    lam = undefined;
  }
  const v = parseNumber(st.text);
  const fo = factor(spec, st.unit, lam);
  const fn = factor(spec, newUnit, lam);
  const text = v !== undefined && fo !== undefined && fn !== undefined ? formatG((v * fo) / fn) : st.text;
  return { ...form, [key]: { kind: 'quantity', text, unit: newUnit } };
}

/** Saved form (same idea as the settings file of the other frontends: text as typed plus the unit). */
export type SavedForm = Record<
  string,
  { value?: string; unit?: string; flag?: boolean; choice?: number; material?: string }
>;

export function toSaved(form: FormState): SavedForm {
  const out: SavedForm = {};
  for (const [k, f] of Object.entries(form)) {
    out[k] =
      f.kind === 'quantity'
        ? { value: f.text, ...(f.unit ? { unit: f.unit } : {}) }
        : f.kind === 'flag'
          ? { flag: f.value }
          : f.kind === 'choice'
            ? { choice: f.index }
            : { material: f.id };
  }
  return out;
}

/** Restore saved fields; unknown keys, wrong kinds and invalid units are ignored. A saved material that is
 * unknown (or of the wrong class) is ignored too, and a picked material shows its current values. */
export function loadSaved(specs: ParamSpec[], mats: Materials, form: FormState, saved: unknown): FormState {
  let out = loadSavedFields(specs, form, saved);
  const s = (typeof saved === 'object' && saved !== null ? saved : {}) as SavedForm;
  for (const spec of specs) {
    const id = s[spec.key]?.material;
    if ('Material' in spec.kind && typeof id === 'string') out = pickMaterial(specs, mats, out, spec.key, id);
  }
  return out;
}

function loadSavedFields(specs: ParamSpec[], form: FormState, saved: unknown): FormState {
  if (typeof saved !== 'object' || saved === null) return form;
  const s = saved as SavedForm;
  const out: FormState = { ...form };
  for (const spec of specs) {
    const sv = s[spec.key];
    const cur = out[spec.key];
    if (!sv || typeof sv !== 'object' || !cur) continue;
    if (cur.kind === 'flag' && typeof sv.flag === 'boolean') out[spec.key] = { kind: 'flag', value: sv.flag };
    else if (cur.kind === 'choice') {
      const k = spec.kind;
      const n = 'Choice' in k ? k.Choice[0].length : 0;
      if (Number.isInteger(sv.choice) && (sv.choice as number) >= 0 && (sv.choice as number) < n)
        out[spec.key] = { kind: 'choice', index: sv.choice as number };
    } else if (cur.kind === 'quantity') {
      const fixed = 'Number' in spec.kind;
      const unit =
        !fixed && typeof sv.unit === 'string' && unitOptions(spec).includes(sv.unit) ? sv.unit : cur.unit;
      const text = typeof sv.value === 'string' ? sv.value : cur.text;
      out[spec.key] = { kind: 'quantity', text, unit };
    }
  }
  return out;
}

// ------------------------------------------------------------------------------------------------
// Materials (port of transverse-gui/form_materials.rs)

/** The library, the user's own materials and their values at a frequency (the wasm module; tests pass their
 * own). */
export interface Materials {
  library: Material[];
  own: Material[];
  /** values of a material at a frequency [Hz] (stated values without one), in the order of the fields */
  valuesAt: (m: Material, fHz: number | undefined) => number[];
}

/** A material by id: from the library or the user's own. */
export const findMaterial = (mats: Materials, id: string): Material | undefined =>
  mats.library.find((m) => m.id === id) ?? mats.own.find((m) => m.id === id);

/** The name a material field shows for an id ("Custom" for none). */
export const materialLabel = (mats: Materials, id: string): string => findMaterial(mats, id)?.name ?? 'Custom';

/** The prefix of the ids of the user's own materials. */
export const OWN_PREFIX = 'user:';
export const isOwn = (m: Material) => m.id.startsWith(OWN_PREFIX);

/** The form after the own materials changed (`mats` holds the new list): a field whose material is gone falls
 * back to CUSTOM and keeps the values it shows; the others show the new values. */
export function ownMaterialsChanged(specs: ParamSpec[], mats: Materials, form: FormState): FormState {
  let out = form;
  for (const spec of specs) {
    const st = form[spec.key];
    if (st?.kind === 'material' && st.id !== CUSTOM && !findMaterial(mats, st.id))
      out = { ...out, [spec.key]: { kind: 'material', id: CUSTOM } };
  }
  return refreshMaterials(specs, mats, out);
}

/** The material fields that show the material `id`, named with their group ("Material (lower half)": several
 * groups have a field "Material"). */
export const fieldsUsing = (specs: ParamSpec[], form: FormState, id: string): string[] =>
  specs
    .filter((s) => { const st = form[s.key]; return st?.kind === 'material' && st.id === id; })
    .map((s) => `${s.label} (${s.group.toLowerCase()})`);

/** The values typed in the fields a material field controls, as the properties of a new material ("Save as
 * material"); undefined if one of them is no number. */
export function typedProperties(specs: ParamSpec[], form: FormState, key: string): Material['properties'] | undefined {
  const spec = specs.find((s) => s.key === key);
  if (!spec || !('Material' in spec.kind)) return undefined;
  const value = (field: string | undefined) => {
    const target = specs.find((s) => s.key === field);
    const st = field === undefined ? undefined : form[field];
    if (!target || st?.kind !== 'quantity') return undefined;
    const v = parseNumber(st.text);
    const f = factor(target, st.unit, undefined);
    return v !== undefined && f !== undefined ? v * f : undefined;
  };
  const [a, b] = spec.kind.Material.fields;
  if (spec.kind.Material.class === 'conductor') {
    const sigma = value(a);
    return sigma === undefined ? undefined : { Conductor: { sigma } };
  }
  const er = value(a);
  const tand = value(b);
  return er === undefined || tand === undefined ? undefined : { Dielectric: { er, tand } };
}

export const materialClass = (m: Material): MaterialClass => ('Conductor' in m.properties ? 'conductor' : 'dielectric');

/** Significant digits of the er and tan d a picked dielectric shows (the analysis uses the exact values). */
export const DIELECTRIC_DIGITS = 3;

const frequencySpec = (specs: ParamSpec[]) => specs.find((s) => 'Frequency' in s.kind);

/** The frequency typed in the form [Hz], if its text is a number. */
export function frequencyOf(specs: ParamSpec[], form: FormState): number | undefined {
  const spec = frequencySpec(specs);
  const st = spec && form[spec.key];
  if (!spec || st?.kind !== 'quantity') return undefined;
  const v = parseNumber(st.text);
  const f = factor(spec, st.unit, undefined);
  return v !== undefined && f !== undefined ? v * f : undefined;
}

/** The frequency as its field shows it, e.g. "2.4 GHz", if its text is a number. */
export function frequencyText(specs: ParamSpec[], form: FormState): string | undefined {
  const spec = frequencySpec(specs);
  const st = spec && form[spec.key];
  if (st?.kind !== 'quantity') return undefined;
  const v = parseNumber(st.text);
  return v === undefined ? undefined : `${formatG(v)} ${st.unit}`;
}

/** Pick a material in a material field: a material (library or own) writes its values at the typed frequency into the
 * fields it controls (in their display units); CUSTOM leaves them as they are. An unknown id or one of another
 * class is ignored. */
export function pickMaterial(specs: ParamSpec[], mats: Materials, form: FormState, key: string, id: string): FormState {
  const spec = specs.find((s) => s.key === key);
  if (!spec || !('Material' in spec.kind)) return form;
  const m = findMaterial(mats, id);
  if (m ? materialClass(m) !== spec.kind.Material.class : id !== CUSTOM) return form;
  return refreshMaterials(specs, mats, { ...form, [key]: { kind: 'material', id } });
}

/** The form with the values of every picked material at the typed frequency in the fields it controls
 * (the stated values while the frequency is no number). Applied after every change of the form. */
export function refreshMaterials(specs: ParamSpec[], mats: Materials, form: FormState): FormState {
  const f = frequencyOf(specs, form);
  let out = form;
  for (const spec of specs) {
    const st = form[spec.key];
    if (!('Material' in spec.kind) || st?.kind !== 'material') continue;
    const m = findMaterial(mats, st.id);
    if (!m) continue;
    const values = mats.valuesAt(m, f);
    // a dielectric's values come from a model at the frequency: three significant digits
    const dielectric = spec.kind.Material.class === 'dielectric';
    const show = (v: number) => (dielectric ? formatSig(v, DIELECTRIC_DIGITS) : formatG(v));
    spec.kind.Material.fields.forEach((field, i) => {
      const target = specs.find((s) => s.key === field);
      const cur = out[field];
      if (!target || cur?.kind !== 'quantity' || values[i] === undefined) return;
      const text = show(values[i] / (factor(target, cur.unit, undefined) ?? 1));
      if (text !== cur.text) out = { ...out, [field]: { ...cur, text } };
    });
  }
  return out;
}

/** The picked material that sets a field, if one does. */
function lockingMaterial(specs: ParamSpec[], mats: Materials, form: FormState, key: string): Material | undefined {
  for (const s of specs) {
    if (!('Material' in s.kind) || !s.kind.Material.fields.includes(key)) continue;
    const st = form[s.key];
    if (st?.kind === 'material') return findMaterial(mats, st.id);
  }
  return undefined;
}

/** Whether a field is set by a picked material (and so cannot be edited). */
export function isLocked(specs: ParamSpec[], mats: Materials, form: FormState, key: string): boolean {
  return lockingMaterial(specs, mats, form, key) !== undefined;
}

/** Whether a field shows the value of a dielectric at the typed frequency (which the form then names). */
export function atFrequency(specs: ParamSpec[], mats: Materials, form: FormState, key: string): boolean {
  const m = lockingMaterial(specs, mats, form, key);
  return m !== undefined && materialClass(m) === 'dielectric';
}
