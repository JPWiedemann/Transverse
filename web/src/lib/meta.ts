// The cheap, synchronous calls of the wasm module (form specs, wavelength) run on the page
// thread; only the solver runs in the worker. The module is small, so loading it twice is fine.

import init, { colormap, defaults, line_types, material_check, material_search, material_values, materials, param_specs, schematic, wavelength_mm } from '../../pkg/transverse_wasm.js';
import type { LineInfo, Material, MaterialClass, ParamSet, ParamSpec, Schematic } from './types';

export async function loadMeta(): Promise<void> {
  await init();
}

export const lineTypes = (): LineInfo[] => JSON.parse(line_types()) as LineInfo[];
export const paramSpecs = (line: string): ParamSpec[] => JSON.parse(param_specs(line)) as ParamSpec[];
/** The built-in materials, for the material fields of the form. */
export const materialLibrary = (): Material[] => JSON.parse(materials()) as Material[];
/** The materials of a class among the own ones and the library that match a query, best first (fuzzy, the same
 * search as the desktop app). */
export const searchMaterials = (cls: MaterialClass, query: string, own: Material[]): { custom: boolean; ids: string[] } =>
  JSON.parse(material_search(cls, query, JSON.stringify(own))) as { custom: boolean; ids: string[] };
/** The values of a material at a frequency [Hz] (the stated values without one), in the order of the fields a
 * material field controls. */
export const materialValuesAt = (m: Material, fHz: number | undefined): number[] =>
  Array.from(material_values(JSON.stringify(m), fHz));
/** Why a material cannot be used (the solver's checks), undefined if it can. */
export const checkMaterial = (m: Material): string | undefined => material_check(JSON.stringify(m)) ?? undefined;
export const paramDefaults = (line: string): ParamSet => JSON.parse(defaults(line)) as ParamSet;

export function wavelengthOf(line: string): (set: ParamSet) => number | undefined {
  return (set) => {
    try {
      return wavelength_mm(line, JSON.stringify(set)) ?? undefined;
    } catch {
      return undefined;
    }
  };
}

/** Sketch of the cross-section for the given parameters (internal units), `null` if there is none. */
export const schematicOf = (line: string, set: ParamSet): Schematic | null =>
  JSON.parse(schematic(line, JSON.stringify(set))) as Schematic | null;

/** The 256 colours of a colour map ("Inferno", "Viridis", "Greys") as RGB bytes. */
export const colormapTable = (name: string): Uint8Array => colormap(name);
