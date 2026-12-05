// The logic behind the material dialog: the editable draft of an own material with the frequency model of a
// dielectric, the rules for names and ids, and the file format of import and export. It lives in Rust
// (`transverse_lines::materials::draft`, shared with the desktop app); these are its calls through the wasm
// module, which must be loaded first (`loadMeta`).

import {
  draft_derived,
  draft_describes,
  draft_duplicate,
  draft_new,
  draft_of,
  draft_paste,
  draft_preview,
  draft_set_entry,
  draft_to_material,
  material_curves,
  material_next_id,
  material_notes,
  material_summary,
  materials_export,
  materials_import,
  permeability_text,
} from '../../pkg/transverse_wasm.js';
import type { Material, MaterialClass, MaterialCurves, MaterialProperties, Permeability } from './types';

export type Model = 'Constant' | 'Wideband' | 'Debye' | 'Table';
export type WidebandEntry = 'Point' | 'Parameters';

export const MODELS: [Model, string][] = [
  ['Constant', 'Constant'],
  ['Wideband', 'Djordjevic-Sarkar'],
  ['Debye', 'Multi-pole Debye'],
  ['Table', 'Table'],
];

/** The texts of an own material as the editor shows them (kept as typed, like the form). */
export interface Draft {
  /** the id of the material it edits, or the id a new one will get */
  id: string;
  /** not saved yet */
  is_new: boolean;
  class: MaterialClass;
  name: string;
  notes: string;
  model: Model;
  /** constant, and the point of a Djordjevic-Sarkar model */
  er: string;
  tand: string;
  freq: string;
  freq_unit: string;
  entry: WidebandEntry;
  eps_inf: string;
  delta: string;
  /** the relaxation band f1, f2: [text, unit] */
  band: [[string, string], [string, string]];
  debye_inf: string;
  /** poles: [step, frequency in pole_unit] */
  poles: [string, string][];
  pole_unit: string;
  /** rows: [frequency in row_unit, Dk, Df] */
  rows: [string, string, string][];
  row_unit: string;
  /** conductivity in MS/m */
  sigma: string;
  /** constant relative permeability of a metal (empty: 1, or `mu_model` when there is one) */
  mu: string;
  /** a frequency-dependent permeability the material came with; kept while `mu` is empty */
  mu_model: Permeability | null;
}

/** An error of the draft, with the field it belongs to ('' for the material as a whole). */
export interface DraftError {
  field: string;
  message: string;
}

const js = (x: unknown) => JSON.stringify(x);

export const draftOf = (m: Material): Draft => JSON.parse(draft_of(js(m))) as Draft;

/** A new material of a class with the given values (or typical ones). */
export const newDraft = (id: string, cls: MaterialClass, properties?: MaterialProperties): Draft =>
  JSON.parse(draft_new(id, cls, properties ? js(properties) : undefined)) as Draft;

/** The material the draft describes, or the first error (names unique among `own`, apart from the library's). */
export function toMaterial(d: Draft, own: Material[]): Material | DraftError {
  const r = JSON.parse(draft_to_material(js(d), js(own))) as { material: Material } | { error: DraftError };
  return 'material' in r ? r.material : r.error;
}

export const isDraftError = (x: Material | DraftError): x is DraftError => 'message' in x && !('properties' in x);

/** Whether the draft describes the material as it is saved (no unsaved changes). */
export const describes = (d: Draft, m: Material): boolean => draft_describes(js(d), js(m));

/** The material for the preview (no name needed), null if the draft is not valid. */
export const draftPreview = (d: Draft): Material | null => JSON.parse(draft_preview(js(d))) as Material | null;

/** eps_inf and delta_eps of the Djordjevic-Sarkar model through the draft's point, if it makes one. */
export const derived = (d: Draft): { eps_inf: number; delta: number } | null =>
  JSON.parse(draft_derived(js(d))) as { eps_inf: number; delta: number } | null;

/** The draft with the Djordjevic-Sarkar model entered the other way, the values carried over. */
export const setEntry = (d: Draft, entry: WidebandEntry): Draft => JSON.parse(draft_set_entry(js(d), entry)) as Draft;

/** Pasted rows (frequency, Dk, Df) as the table; the note says what happened. */
export const pasteRows = (d: Draft, text: string): { draft: Draft; note: string } =>
  JSON.parse(draft_paste(js(d), text)) as { draft: Draft; note: string };

/** A copy of a material (built-in or own) as a new own material. */
export const duplicate = (m: Material, own: Material[]): Draft => JSON.parse(draft_duplicate(js(m), js(own))) as Draft;

/** An id for a new own material. */
export const nextId = (own: Material[]): string => material_next_id(js(own));

/** A short description of the values ("er 3.66, tan d 0.0037 at 10 GHz", "table, 5 rows, ..."). */
export const summary = (m: Material): string => material_summary(js(m));

/** A metal's permeability in a few words (1 when it has none). */
export const permeabilityText = (mu: Permeability | undefined): string => permeability_text(js(mu ?? { Constant: 1 }));

/** er and tan d over frequency, null for a metal. */
export const curves = (m: Material): MaterialCurves | null => JSON.parse(material_curves(js(m))) as MaterialCurves | null;

/** Notes on a dielectric's model at the analysis frequency [Hz]. */
export const notes = (m: Material, fHz: number | undefined): string[] => JSON.parse(material_notes(js(m), fHz)) as string[];

/** The text of an export file (the same format as the desktop app's). */
export const exportText = (own: Material[]): string => materials_export(js(own));

export interface Imported {
  added: Material[];
  /** name and reason of each material that was not taken */
  skipped: [string, string][];
  /** materials renamed because their name was taken: [old, new] */
  renamed: [string, string][];
}

/** Read an exported file: every usable material gets a new id and, on a clash, a new name. Throws for a file
 * that is no material file. */
export const importText = (text: string, own: Material[]): Imported => JSON.parse(materials_import(text, js(own))) as Imported;
