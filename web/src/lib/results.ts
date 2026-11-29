import type { ResultRow } from './types';
import type { UnitSystem } from './units';

/** The unit and the values of a result row in a unit system. */
export function shownRow(row: ResultRow, units: UnitSystem): { unit: string; cells: string[] } {
  return units === 'imperial' && row.imperial ? row.imperial : row;
}
