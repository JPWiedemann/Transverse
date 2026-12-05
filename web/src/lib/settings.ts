// Per-viewer settings in the browser's localStorage (form values per line type, synthesis
// target, theme). Everything is optional: with storage blocked the page works without it.

import type { SavedForm } from './form';
import type { UnitSystem } from './loss';
import type { Material, SynthTarget } from './types';

export type Theme = 'system' | 'light' | 'dark';
export type FieldMode = 'e_db_lines' | 'e_db' | 'e_linear' | 'potential' | 'permittivity' | 'mesh';
export const FIELD_MODES: FieldMode[] = ['e_db_lines', 'e_db', 'e_linear', 'potential', 'permittivity', 'mesh'];

export interface LineSettings {
  form?: SavedForm;
  synthTarget?: string;
  /** the synthesis target values as typed, one per quantity ("Z0", "Zdiff", "Zcomm") */
  targets?: Record<string, string>;
  /** older settings: one value for the first target and one for the second */
  synthZ0?: string;
  synthSecond?: string;
  /** electrical length to reach in degrees, as typed; empty keeps the line length */
  synthPhase?: string;
}

export interface Settings {
  theme: Theme;
  units: UnitSystem;
  lossFmaxText: string;
  lossFmaxUnit: string;
  /** logarithmic frequency axis of the loss plot */
  lossLog: boolean;
  /** lower end of the logarithmic axis: text and unit */
  lossFminText: string;
  lossFminUnit: string;
  fieldMode: FieldMode;
  showEq: boolean;
  showMesh: boolean;
  dbRange: number;
  /** the groups of the form that are folded away */
  collapsed: string[];
  lines: Record<string, LineSettings>;
  /** the user's own materials (checked again by the app when loaded) */
  materials: Material[];
}

const KEY = 'transverse.settings.v1';

export function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const s = JSON.parse(raw) as Partial<Settings>;
      const theme = s.theme === 'light' || s.theme === 'dark' ? s.theme : 'system';
      return {
        ...defaults(),
        theme,
        units: s.units === 'imperial' ? 'imperial' : 'metric',
        lossFmaxText: typeof s.lossFmaxText === 'string' ? s.lossFmaxText : '20',
        lossFmaxUnit: typeof s.lossFmaxUnit === 'string' ? s.lossFmaxUnit : 'GHz',
        lossLog: s.lossLog === true,
        lossFminText: typeof s.lossFminText === 'string' ? s.lossFminText : '1',
        lossFminUnit: typeof s.lossFminUnit === 'string' ? s.lossFminUnit : 'MHz',
        fieldMode: FIELD_MODES.find((m) => m === s.fieldMode) ?? 'e_db_lines',
        showEq: typeof s.showEq === 'boolean' ? s.showEq : true,
        showMesh: typeof s.showMesh === 'boolean' ? s.showMesh : false,
        dbRange: typeof s.dbRange === 'number' && s.dbRange >= 5 && s.dbRange <= 200 ? s.dbRange : 40,
        collapsed: Array.isArray(s.collapsed) ? s.collapsed.filter((g) => typeof g === 'string') : [],
        lines: typeof s.lines === 'object' && s.lines !== null ? migrateLines(s.lines) : {},
        materials: Array.isArray(s.materials) ? s.materials.filter(isMaterialShape) : [],
      };
    }
  } catch {
    // unreadable or blocked: start with defaults
  }
  return defaults();
}

const DEFAULT_TARGETS: Record<string, string> = { Z0: '50', Zdiff: '100', Zcomm: '30' };

/** The target value of every quantity the synthesis targets of a line type solve for. The single values of older
 * settings belong to the quantities of the target that was chosen then. */
export function loadTargets(saved: LineSettings | undefined, targets: SynthTarget[]): Record<string, string> {
  const quantities = targets.flatMap((t) => (t.second ? [t.quantity, t.second] : [t.quantity]));
  const out = Object.fromEntries(quantities.map((q) => [q, DEFAULT_TARGETS[q] ?? '50']));
  if (saved?.targets) {
    for (const [q, text] of Object.entries(saved.targets)) if (typeof text === 'string') out[q] = text;
    return out;
  }
  const chosen = targets.find((t) => t.id === saved?.synthTarget);
  if (typeof saved?.synthZ0 === 'string') out[chosen?.quantity ?? 'Z0'] = saved.synthZ0;
  if (typeof saved?.synthSecond === 'string') out[chosen?.second ?? 'Zcomm'] = saved.synthSecond;
  return out;
}

/** Ids that line types had before: settings saved under them are read under the current id. */
const RENAMED_LINES: [string, string][] = [['cpwg_inner', 'planar']];

export function migrateLines(lines: Record<string, LineSettings>): Record<string, LineSettings> {
  const out = { ...lines };
  for (const [old, now] of RENAMED_LINES) {
    const saved = out[old];
    if (saved) {
      out[now] ??= saved;
      delete out[old];
    }
  }
  return out;
}

function defaults(): Settings {
  return { theme: 'system', units: 'metric', lossFmaxText: '20', lossFmaxUnit: 'GHz', lossLog: false, lossFminText: '1', lossFminUnit: 'MHz', fieldMode: 'e_db_lines', showEq: true, showMesh: false, dbRange: 40, collapsed: [], lines: {}, materials: [] };
}

/** Whether a stored value has the shape of a material (its values are checked by the solver's rules later). */
function isMaterialShape(m: unknown): m is Material {
  const x = m as Partial<Material>;
  return (
    typeof x === 'object' && x !== null && typeof x.id === 'string' && typeof x.name === 'string' &&
    typeof x.properties === 'object' && x.properties !== null && typeof x.source === 'string'
  );
}

export function saveSettings(s: Settings): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    // storage full or blocked: ignore
  }
}

export function applyTheme(theme: Theme): void {
  if (theme === 'system') document.documentElement.removeAttribute('data-theme');
  else document.documentElement.setAttribute('data-theme', theme);
}
