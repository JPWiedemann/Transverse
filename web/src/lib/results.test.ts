import { describe, expect, it } from 'vitest';
import { shownRow } from './results';

describe('shownRow', () => {
  const row = {
    label: 'Total loss',
    unit: 'dB/mm',
    cells: ['0.5'],
    imperial: { unit: 'dB/in', cells: ['12.7'] },
    indent: 0,
  };

  it('shows the unit of the system', () => {
    expect(shownRow(row, 'metric')).toMatchObject({ unit: 'dB/mm', cells: ['0.5'] });
    expect(shownRow(row, 'imperial')).toMatchObject({ unit: 'dB/in', cells: ['12.7'] });
  });

  it('keeps a value without an imperial form', () => {
    expect(shownRow({ ...row, imperial: null }, 'imperial').unit).toBe('dB/mm');
  });
});
