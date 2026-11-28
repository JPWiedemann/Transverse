import { describe, expect, it } from 'vitest';
import { loadTargets, migrateLines } from './settings';
import type { SynthTarget } from './types';

describe('saved settings', () => {
  it('are found under the new id of a renamed line type', () => {
    const old = { synthZ0: '42' };
    expect(migrateLines({ cpwg_inner: old })).toEqual({ planar: old });
    // what was already saved under the new id wins
    expect(migrateLines({ cpwg_inner: old, planar: { synthZ0: '35' } })).toEqual({ planar: { synthZ0: '35' } });
    expect(migrateLines({})).toEqual({});
  });
});

describe('synthesis target values', () => {
  const t = (id: string, quantity: string, second: string | null = null): SynthTarget => ({ id, label: id, quantity, second, visible_when: [] });
  const targets = [t('w', 'Z0'), t('d', 'Zdiff'), t('pair_wd', 'Zdiff', 'Zcomm')];

  it('are kept per quantity', () => {
    expect(loadTargets(undefined, targets)).toEqual({ Z0: '50', Zdiff: '100', Zcomm: '30' });
    const saved = { targets: { Z0: '45', Zdiff: '90' } };
    expect(loadTargets(saved, targets)).toEqual({ Z0: '45', Zdiff: '90', Zcomm: '30' });
  });

  it('from older settings go to the quantity they were for', () => {
    const old = { synthZ0: '92', synthSecond: '29' };
    expect(loadTargets({ ...old, synthTarget: 'd' }, targets)).toEqual({ Z0: '50', Zdiff: '92', Zcomm: '29' });
    expect(loadTargets({ ...old, synthTarget: 'w' }, targets)).toEqual({ Z0: '92', Zdiff: '100', Zcomm: '29' });
  });
});
