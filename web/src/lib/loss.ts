// Loss-versus-frequency data: sweep, curves, plot range and readout. Port of the helpers of
// transverse-gui/views/loss.rs; the numbers come from the wasm module (`sample`).

import { SAMPLE_COLUMNS } from './engine';
import type { DielectricInfo } from './types';
import { FREQ_UNITS, factor, formatG, parseNumber, type UnitSystem } from './units';

export type { UnitSystem };

export const POINTS = 400;
export const DEFAULT_FMAX_HZ = 20e9;
/** Extra room to the right when the set frequency is at or above f max. */
export const RANGE_MARGIN = 1.02;
/** Np/m -> dB/m is 20 / ln(10) (same as transverse_core::NP2DB). */
export const NP2DB = 20 / Math.LN10;
export const MM_PER_INCH = 25.4;

/** Default lower end of a logarithmic axis [Hz] (DC has no place on it); the "f min" entry changes it. */
export const DEFAULT_LOG_FMIN_HZ = 1e6;

/** The lower end of a logarithmic axis [Hz] from the "f min" entry (port of `log_fmin_hz`): the entry if it lies
 * above 0 and below `fmaxHz`, else 1 MHz, or a thousandth of `fmaxHz` when that is 1 MHz or less. */
export function logFminHz(text: string, unit: string, fmaxHz: number): number {
  const v = parseNumber(text);
  const f = factor(FREQ_UNITS, unit, undefined);
  const entry = v !== undefined && f !== undefined ? v * f : undefined;
  if (entry !== undefined && entry > 0 && entry < fmaxHz) return entry;
  return DEFAULT_LOG_FMIN_HZ < fmaxHz ? DEFAULT_LOG_FMIN_HZ : fmaxHz / 1e3;
}

/** Whether the "f min" entry cannot be used with a plot up to `fmaxHz`. */
export function fminBad(text: string, unit: string, fmaxHz: number): boolean {
  const v = parseNumber(text);
  const f = factor(FREQ_UNITS, unit, undefined);
  return v === undefined || f === undefined || v * f <= 0 || v * f >= fmaxHz;
}

/** The frequency axis (port of `FreqAxis` in transverse-gui/views/loss.rs): plot x from a frequency in GHz and
 * back; a logarithmic axis plots log10(f / GHz). */
export class FreqAxis {
  /** `fminHz`: lower end of a logarithmic axis [Hz]. */
  constructor(
    readonly log: boolean,
    readonly fminHz = DEFAULT_LOG_FMIN_HZ,
  ) {}

  x(fGhz: number): number {
    return this.log ? Math.log10(Math.max(fGhz, this.fminHz / 1e9)) : fGhz;
  }

  ghz(x: number): number {
    return this.log ? 10 ** x : x;
  }

  /** The lower end of the full range [GHz]: 0, or f min on a logarithmic axis. */
  fminGhz(): number {
    return this.log ? this.fminHz / 1e9 : 0;
  }

  /** The frequencies of the curves [Hz] up to `fmaxHz`: evenly spaced, or evenly in the logarithm from f min. */
  sweep(fmaxHz: number): number[] {
    if (!this.log || fmaxHz <= this.fminHz) return sweep(fmaxHz, POINTS);
    const [a, b] = [Math.log(this.fminHz), Math.log(fmaxHz)];
    return Array.from({ length: POINTS }, (_, k) => Math.exp(a + ((b - a) * k) / (POINTS - 1)));
  }
}

/** A frequency in the largest unit that keeps it at 1 or more, e.g. "1 kHz", "100 MHz", "2.5 GHz". */
export function freqLabel(hz: number): string {
  const [u, k] = [...FREQ_UNITS].reverse().find(([, k]) => hz >= k * (1 - 1e-9)) ?? FREQ_UNITS[0]!;
  return `${formatG(hz / k)} ${u}`;
}

/** Ticks of a logarithmic axis between the plot x `lo` and `hi`: every decade, labelled; with few decades also
 * 2..9 times each, unlabelled (minor). */
export function logTicks(lo: number, hi: number): { value: number; label: string; minor: boolean }[] {
  const out: { value: number; label: string; minor: boolean }[] = [];
  if (!(hi > lo)) return out;
  for (let d = Math.floor(lo); d <= Math.ceil(hi); d++) {
    out.push({ value: d, label: freqLabel(10 ** d * 1e9), minor: false });
    if (hi - lo < 6) for (let k = 2; k < 10; k++) out.push({ value: d + Math.log10(k), label: '', minor: true });
  }
  return out.filter((t) => t.value >= lo && t.value <= hi);
}

/** `n` frequencies from `fmax / n` to `fmax`. */
export function sweep(fmaxHz: number, n: number): number[] {
  return Array.from({ length: n }, (_, k) => (fmaxHz * (k + 1)) / n);
}

/** The "f max" entry [Hz]; an invalid entry falls back to 20 GHz. */
export function fmaxHz(text: string, unit: string): number {
  const v = parseNumber(text);
  const f = factor(FREQ_UNITS, unit, undefined);
  return v !== undefined && f !== undefined && v * f > 0 ? v * f : DEFAULT_FMAX_HZ;
}

/** Upper end of the plot: the entry, unless the set frequency is at or above it. Then the plot
 * extends 2 % past that frequency, so its marker is never exactly on the edge. */
export function effectiveFmaxHz(entryHz: number, floorHz: number): number {
  return Number.isFinite(floorHz) && floorHz > 0 && floorHz >= entryHz ? floorHz * RANGE_MARGIN : entryHz;
}

export interface Curves {
  /** GHz */
  f: number[];
  /** dB/mm */
  conductor: number[];
  dielectric: number[];
  total: number[];
  /** the part of the conductor loss on faces with a surface finish; null without a finish */
  finish: number[] | null;
}

/** Rows of `SAMPLE_COLUMNS` per frequency -> curves in dB/mm. */
export function curvesFrom(freqsHz: number[], data: Float64Array): Curves {
  const n = SAMPLE_COLUMNS.length;
  const ic = SAMPLE_COLUMNS.indexOf('alpha_c');
  const id = SAMPLE_COLUMNS.indexOf('alpha_d');
  const ifin = SAMPLE_COLUMNS.indexOf('alpha_c_finish');
  const toDbMm = NP2DB / 1000;
  const finish: number[] = [];
  const out: Curves = { f: [], conductor: [], dielectric: [], total: [], finish: null };
  freqsHz.forEach((f, k) => {
    const c = (data[k * n + ic] ?? 0) * toDbMm;
    const d = (data[k * n + id] ?? 0) * toDbMm;
    out.f.push(f / 1e9);
    out.conductor.push(c);
    out.dielectric.push(d);
    out.total.push(c + d);
    finish.push((data[k * n + ifin] ?? 0) * toDbMm);
  });
  if (finish.some((v) => v > 0)) out.finish = finish;
  return out;
}

/** Top of the y range that fits `totals` (dB/mm): 5 % above the maximum. */
export function yTop(totals: number[]): number {
  const m = totals.reduce((a, b) => Math.max(a, b), 0);
  return m > 0 ? 1.05 * m : 1;
}

/** (primary unit, factor from dB/mm, secondary unit, factor from dB/mm) */
export function lossAxes(units: UnitSystem): { label: string; k: number; other: string; kOther: number } {
  return units === 'metric'
    ? { label: 'Loss [dB/mm]', k: 1, other: 'dB/in', kOther: MM_PER_INCH }
    : { label: 'Loss [dB/in]', k: MM_PER_INCH, other: 'dB/mm', kOther: 1 };
}

/** Cursor readout for one sample row at `fGhz`: the unit system's unit first. */
export function readoutText(row: ArrayLike<number>, fGhz: number, units: UnitSystem): string {
  const toDbMm = NP2DB / 1000;
  const ac = (row[SAMPLE_COLUMNS.indexOf('alpha_c')] ?? 0) * toDbMm;
  const ad = (row[SAMPLE_COLUMNS.indexOf('alpha_d')] ?? 0) * toDbMm;
  const af = (row[SAMPLE_COLUMNS.indexOf('alpha_c_finish')] ?? 0) * toDbMm;
  const { k, kOther, other } = lossAxes(units);
  const u1 = units === 'metric' ? 'dB/mm' : 'dB/in';
  const v = (name: string, dbMm: number) =>
    `${name}: ${(dbMm * k).toFixed(5)} ${u1} (${(dbMm * kOther).toFixed(4)} ${other})`;
  const fin = af > 0 ? `    ${v('of it on finished faces', af)}` : '';
  return `f = ${formatG(fGhz)} GHz    ${v('Conductor', ac)}${fin}    ${v('Dielectric', ad)}    ${v('Total', ac + ad)}`;
}

/** What the loss plot says of the dielectrics (port of `DielectricInfo::caption`). */
export const dielectricCaption = (info: DielectricInfo | undefined): string =>
  info?.dispersive ? 'er, tan d of the materials at each frequency' : 'er, tan d constant';

/** A note when a plot from 0 to `fmaxHz` shows much of the frequencies outside a material table (port of
 * `DielectricInfo::range_note`): the plot starts at 0, so a table that begins in its first 2 % is fine. */
export function tableRangeNote(info: DielectricInfo | undefined, fmaxHz: number): string | undefined {
  const t = info?.tables.find(([a, b]) => fmaxHz > b * (1 + 1e-9) || a > 0.02 * fmaxHz);
  return t ? `Outside ${formatG(t[0] / 1e9)} to ${formatG(t[1] / 1e9)} GHz a material table holds its end values.` : undefined;
}
