// Where a cell's chips sit, in a 100 × 100 box: shared by the board's cells (CellFace) and the
// analysis panel's mini boards (mini-board.ts), so that both draw a cell alike. A cell has
// threshold − 1 slots, the most chips a stable vertex holds, so the threshold reads without
// numbers.

/** A point of the 100 × 100 box. */
export type Slot = readonly [number, number];

/** Where `count` slots sit: one in the centre, two on a diagonal, three in a triangle, … */
export function slotsOf(count: number): readonly Slot[] {
  if (count === 1) {
    return [[50, 50]];
  }
  const start = count === 2 ? (-3 * Math.PI) / 4 : -Math.PI / 2;
  const radius = count <= 3 ? 21 : 30;
  return Array.from({ length: count }, (_, i) => {
    const angle = start + (2 * Math.PI * i) / count;
    return [50 + radius * Math.cos(angle), 50 + radius * Math.sin(angle)] as const;
  });
}

/** The radius of a chip, when there are `count` slots. */
export function chipRadius(count: number): number {
  return count <= 1 ? 24 : count === 2 ? 18 : count === 3 ? 16 : 12;
}
