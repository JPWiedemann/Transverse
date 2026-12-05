// The logic behind the material dialog, without any drawing: the editable draft of an own material, the rules
// for names and ids, and the file format of import and export. Port of transverse-gui/material_draft.rs.

import { OWN_PREFIX, materialClass } from './form';
import type { Material, MaterialClass } from './types';
import { FREQ_UNITS, factor as unitFactor, formatG, parseNumber } from './units';

/** The texts of an own material as the editor shows them (kept as typed, like the form). */
export interface Draft {
  /** the id of the material it edits, or the id a new one will get */
  id: string;
  /** not saved yet */
  isNew: boolean;
  cls: MaterialClass;
  name: string;
  er: string;
  tand: string;
  /** the frequency the dielectric values are given at; empty: constant over frequency */
  freq: string;
  freqUnit: string;
  /** conductivity in MS/m */
  sigma: string;
  notes: string;
}

/** An error of the draft, with the field it belongs to ('' for the material as a whole). */
export interface DraftError {
  field: 'name' | 'er' | 'tand' | 'freq' | 'sigma' | '';
  message: string;
}

/** The solver's checks of a material (the wasm module; tests pass their own). */
export type Check = (m: Material) => string | undefined;

const MS_PER_M = 1e6;

/** The draft of an existing material. */
export function draftOf(m: Material): Draft {
  const p = m.properties;
  const d = 'Dielectric' in p;
  let freq = '';
  let freqUnit = 'GHz';
  if (m.freq_hz !== null && m.freq_hz !== undefined) {
    // the largest unit that keeps it at 1 or more
    const [u, k] = [...FREQ_UNITS].reverse().find(([, k]) => m.freq_hz! >= k) ?? FREQ_UNITS[0]!;
    freq = formatG(m.freq_hz / k);
    freqUnit = u;
  }
  return {
    id: m.id,
    isNew: false,
    cls: materialClass(m),
    name: m.name,
    er: d ? formatG(p.Dielectric.er) : '',
    tand: d ? formatG(p.Dielectric.tand) : '',
    freq,
    freqUnit,
    sigma: d ? '' : formatG(p.Conductor.sigma / MS_PER_M),
    notes: m.source,
  };
}

/** A new material of a class with the given values (or typical ones). */
export function newDraft(id: string, cls: MaterialClass, properties?: Material['properties']): Draft {
  const props = properties ?? (cls === 'dielectric' ? { Dielectric: { er: 4, tand: 0.02 } } : { Conductor: { sigma: 5.8e7 } });
  return { ...draftOf({ id, name: '', properties: props, freq_hz: null, source: '' }), isNew: true };
}

/** Why `name` cannot be used by the own material `id`, if it cannot: names are unique among the own materials
 * and differ from the library's (case and surrounding spaces ignored). */
export function nameClash(name: string, id: string, own: Material[], library: Material[]): string | undefined {
  const key = name.trim().toLowerCase();
  if (library.some((m) => m.name.toLowerCase() === key)) return `'${name.trim()}' is the name of a built-in material`;
  if (own.some((m) => m.id !== id && m.name.trim().toLowerCase() === key)) return `there already is a material named '${name.trim()}'`;
  return undefined;
}

/** The material the draft describes, or the first error. */
export function toMaterial(d: Draft, own: Material[], library: Material[], check: Check): Material | DraftError {
  const name = d.name.trim();
  if (!name) return { field: 'name', message: 'the material needs a name' };
  const clash = nameClash(name, d.id, own, library);
  if (clash) return { field: 'name', message: clash };
  const num = (field: DraftError['field'], text: string): number | DraftError =>
    parseNumber(text) ?? { field, message: `'${text.trim()}' is not a number` };
  let properties: Material['properties'];
  let freq_hz: number | null = null;
  if (d.cls === 'dielectric') {
    const er = num('er', d.er);
    if (typeof er !== 'number') return er;
    const tand = num('tand', d.tand);
    if (typeof tand !== 'number') return tand;
    properties = { Dielectric: { er, tand } };
    if (d.freq.trim()) {
      const f = num('freq', d.freq);
      if (typeof f !== 'number') return f;
      freq_hz = f * (unitFactor(FREQ_UNITS, d.freqUnit, undefined) ?? 1);
    }
  } else {
    const sigma = num('sigma', d.sigma);
    if (typeof sigma !== 'number') return sigma;
    properties = { Conductor: { sigma: sigma * MS_PER_M } };
  }
  const m: Material = { id: d.id, name, properties, freq_hz, source: d.notes.trim() };
  const why = check(m);
  if (why === undefined) return m;
  const field: DraftError['field'] = why.startsWith('er')
    ? 'er'
    : why.startsWith('tan d')
      ? 'tand'
      : why.includes('frequency') || why.includes('causal')
        ? 'freq'
        : why.includes('conductivity')
          ? 'sigma'
          : '';
  return { field, message: why };
}

export const isDraftError = (x: Material | DraftError): x is DraftError => 'message' in x && !('properties' in x);

/** An id for a new own material: `user:<n>` above all ids in use. */
export function nextId(own: Material[]): string {
  const n = Math.max(0, ...own.map((m) => (m.id.startsWith(OWN_PREFIX) ? Number(m.id.slice(OWN_PREFIX.length)) : 0)).filter(Number.isInteger));
  return `${OWN_PREFIX}${n + 1}`;
}

/** A name not used yet, from `name`: "name (2)", "name (3)", ... */
export function freeName(name: string, own: Material[], library: Material[]): string {
  const base = name.trim();
  for (let k = 1; ; k++) {
    const n = k === 1 ? base : `${base} (${k})`;
    if (!nameClash(n, '', own, library)) return n;
  }
}

/** A copy of a material (built-in or own) as a new own material. */
export function duplicate(m: Material, own: Material[], library: Material[]): Draft {
  return { ...draftOf(m), id: nextId(own), isNew: true, name: freeName(`${m.name} (copy)`, own, library) };
}

export const FILE_FORMAT = 'transverse-materials';

/** The text of an export file (the same format as the desktop app's). */
export const exportText = (own: Material[]): string =>
  JSON.stringify({ format: FILE_FORMAT, version: 1, materials: own }, null, 2);

export interface Imported {
  added: Material[];
  /** name and reason of each material that was not taken */
  skipped: [string, string][];
  /** materials renamed because their name was taken: [old, new] */
  renamed: [string, string][];
}

/** Read an exported file: every usable material gets a new id and, on a clash, a new name. Throws for a file
 * that is no material file. */
export function importText(text: string, own: Material[], library: Material[], check: Check): Imported {
  let file: unknown;
  try {
    file = JSON.parse(text);
  } catch (e) {
    throw new Error(`not a material file: ${e instanceof Error ? e.message : String(e)}`);
  }
  const f = file as { format?: unknown; materials?: unknown };
  if (typeof f !== 'object' || f === null || f.format !== FILE_FORMAT || !Array.isArray(f.materials))
    throw new Error('not a material file');
  const out: Imported = { added: [], skipped: [], renamed: [] };
  const all = [...own];
  for (const raw of f.materials as unknown[]) {
    const r = raw as Partial<Material>;
    const name = typeof r?.name === 'string' ? r.name : '?';
    if (typeof r !== 'object' || r === null || typeof r.properties !== 'object' || r.properties === null) {
      out.skipped.push([name, 'not a material']);
      continue;
    }
    const m: Material = {
      id: nextId(all),
      name,
      properties: r.properties,
      freq_hz: typeof r.freq_hz === 'number' ? r.freq_hz : null,
      source: typeof r.source === 'string' ? r.source : '',
    };
    let why: string | undefined;
    try {
      why = check(m);
    } catch (e) {
      why = e instanceof Error ? e.message : String(e);
    }
    if (why !== undefined) {
      out.skipped.push([name, why]);
      continue;
    }
    const free = freeName(name, all, library);
    if (free !== name.trim()) out.renamed.push([name, free]);
    m.name = free;
    all.push(m);
    out.added.push(m);
  }
  return out;
}
