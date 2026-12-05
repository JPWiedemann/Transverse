import { describe, expect, it } from 'vitest';
import { DEFAULT_LOG_FMIN_HZ, FreqAxis, NP2DB, fminBad, logFminHz, POINTS, freqLabel, logTicks, curvesFrom, dielectricCaption, tableRangeNote, effectiveFmaxHz, fmaxHz, lossAxes, readoutText, sweep, yTop } from './loss';

describe('loss helpers', () => {
  it('sweeps from fmax/n to fmax', () => {
    const s = sweep(20e9, 400);
    expect(s).toHaveLength(400);
    expect(s[0]).toBeCloseTo(20e9 / 400, 3);
    expect(s.at(-1)).toBe(20e9);
  });

  it('parses the f max entry with its unit and falls back when invalid', () => {
    expect(fmaxHz('20', 'GHz')).toBe(20e9);
    expect(fmaxHz('500', 'MHz')).toBe(500e6);
    expect(fmaxHz('5,5', 'GHz')).toBe(5.5e9);
    for (const bad of ['', 'abc', '-3', '0']) expect(fmaxHz(bad, 'GHz')).toBe(20e9);
  });

  it('leaves room to the right of the set frequency', () => {
    expect(effectiveFmaxHz(5e9, 2e9)).toBe(5e9);
    expect(effectiveFmaxHz(5e9, 4.9e9)).toBe(5e9);
    expect(effectiveFmaxHz(5e9, 12e9)).toBeCloseTo(12.24e9, 0);
    expect(effectiveFmaxHz(5e9, 5e9)).toBeCloseTo(5.1e9, 0);
    for (const f of [1e9, 5e9, 5.01e9, 12e9, 1e12]) expect(effectiveFmaxHz(5e9, f)).toBeGreaterThanOrEqual(f);
    for (const bad of [Number.NaN, -1, 0]) expect(effectiveFmaxHz(5e9, bad)).toBe(5e9);
  });

  it('converts samples to dB/mm', () => {
    // one row: only alpha_c = 1 Np/m and alpha_d = 2 Np/m matter
    const row = new Float64Array(10);
    row[2] = 1;
    row[3] = 2;
    const c = curvesFrom([1e9], row);
    expect(c.f).toEqual([1]);
    expect(c.conductor[0]).toBeCloseTo(NP2DB / 1000, 15);
    expect(c.total[0]).toBeCloseTo((3 * NP2DB) / 1000, 15);
    expect(yTop(c.total)).toBeCloseTo((1.05 * 3 * NP2DB) / 1000, 15);
    expect(yTop([])).toBe(1);
    expect(c.finish).toBeNull();
    // with a finish: its part of the conductor loss, and in the readout
    row[9] = 0.5;
    expect(curvesFrom([1e9], row).finish?.[0]).toBeCloseTo((0.5 * NP2DB) / 1000, 15);
    expect(readoutText(row, 1, 'metric')).toContain('of it on finished faces: ');
  });

  it('leads the readout with the unit of the selected system', () => {
    const row = new Float64Array(10);
    row[2] = 100;
    row[3] = 50;
    const total = (150 * NP2DB) / 1000;
    expect(readoutText(row, 2, 'metric')).toContain(`Total: ${total.toFixed(5)} dB/mm (${(total * 25.4).toFixed(4)} dB/in)`);
    expect(readoutText(row, 2, 'imperial')).toContain(`Total: ${(total * 25.4).toFixed(5)} dB/in (${total.toFixed(4)} dB/mm)`);
    expect(readoutText(row, 2, 'metric').startsWith('f = 2 GHz')).toBe(true);
    expect(lossAxes('imperial').label).toBe('Loss [dB/in]');
  });

  it('notes plots that leave a material table', () => {
    const info = { dispersive: true, tables: [[1e8, 1e10]] as [number, number][] };
    expect(tableRangeNote(info, 1e10)).toBeUndefined();
    expect(tableRangeNote(info, 5e9)).toBeUndefined();
    expect(tableRangeNote(info, 2e10)).toBe('Outside 0.1 to 10 GHz a material table holds its end values.');
    expect(tableRangeNote(info, 1e9)).toBeDefined();
    expect(dielectricCaption(info)).toBe('er, tan d of the materials at each frequency');
    expect(dielectricCaption({ dispersive: false, tables: [] })).toBe('er, tan d constant');
  });

  it('runs a logarithmic axis from f min', () => {
    const log = new FreqAxis(true, 1e6);
    const fs = log.sweep(20e9);
    expect(fs.length).toBe(POINTS);
    expect(fs[0]! / 1e6).toBeCloseTo(1, 12);
    expect(fs[POINTS - 1]! / 20e9).toBeCloseTo(1, 12);
    const r = fs[1]! / fs[0]!;
    expect(fs.every((f, i) => i === 0 || Math.abs(f / fs[i - 1]! / r - 1) < 1e-9)).toBe(true);
    expect(log.x(1)).toBe(0);
    expect(log.ghz(log.x(2.5))).toBeCloseTo(2.5, 12);
    expect(log.x(0)).toBe(-3);
    expect(log.fminGhz()).toBe(1e-3);
    const lin = new FreqAxis(false);
    expect([lin.x(2.5), lin.ghz(2.5), lin.fminGhz()]).toEqual([2.5, 2.5, 0]);
    expect([freqLabel(1e3), freqLabel(1e8), freqLabel(2.5e9)]).toEqual(['1 kHz', '100 MHz', '2.5 GHz']);
  });

  it('defaults f min to 1 MHz and keeps it below f max', () => {
    expect(DEFAULT_LOG_FMIN_HZ).toBe(1e6);
    expect(logFminHz('1', 'MHz', 20e9)).toBe(1e6);
    expect(logFminHz('10', 'kHz', 20e9)).toBe(1e4);
    for (const bad of ['abc', '0', '-5', '20']) expect(logFminHz(bad, 'GHz', 20e9)).toBe(1e6);
    expect(logFminHz('abc', 'MHz', 1e6)).toBe(1e3);
    expect([fminBad('10', 'kHz', 20e9), fminBad('10', 'kHz', 5e3), fminBad('x', 'kHz', 20e9)]).toEqual([false, true, true]);
  });

  it('marks the decades of a logarithmic axis', () => {
    const few = logTicks(-1, 1);
    expect(few.filter((t) => !t.minor).map((t) => t.label)).toEqual(['100 MHz', '1 GHz', '10 GHz']);
    expect(few.some((t) => t.minor && Math.abs(t.value - Math.log10(2)) < 1e-12 && t.label === '')).toBe(true);
    expect(logTicks(-6, 1.3).every((t) => !t.minor)).toBe(true);
    expect(logTicks(-6, 1.3)[0]!.label).toBe('1 kHz');
    expect(logTicks(1, 1)).toEqual([]);
  });
});
