import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type Position, type TilingKind, centre } from "./layout";
import { type Layout, type Navigation, layoutOf, navigate, settle } from "./navigation";

const navigations: readonly Navigation[] = [
  "up",
  "down",
  "left",
  "right",
  "upAcross",
  "downAcross",
  "rowStart",
  "rowEnd",
  "first",
  "last",
];

/** The keys that move to a next cell, as opposed to the ends of a row or of the board. */
const arrows: readonly Navigation[] = ["up", "down", "left", "right", "upAcross", "downAcross"];

/** Every position of a `rows × cols` rectangle, in row-major order. */
function rectangle(rows: number, cols: number): Position[] {
  return Array.from({ length: rows * cols }, (_, i) => ({
    row: Math.floor(i / cols),
    col: i % cols,
  }));
}

/** A board: a tiling, and a rectangle with or without holes (at least one cell left). */
function arbitraryLayout(options: { readonly holes: boolean }): fc.Arbitrary<Layout> {
  return fc
    .record({
      tiling: fc.constantFrom<TilingKind>("square", "hexagonal"),
      rows: fc.integer({ min: 1, max: 8 }),
      cols: fc.integer({ min: 1, max: 8 }),
    })
    .chain(({ tiling, rows, cols }) => {
      const all = rectangle(rows, cols);
      const cells = options.holes
        ? fc
            .subarray(all, { minLength: 1 })
            .chain((kept) =>
              fc.shuffledSubarray(kept, { minLength: kept.length, maxLength: kept.length }),
            )
        : fc.constant(all);
      return cells.map((kept) => layoutOf(tiling, kept));
    });
}

/** A board and one of its cells. */
function withCell(layouts: fc.Arbitrary<Layout>): fc.Arbitrary<[Layout, Position]> {
  return layouts.chain((layout) => fc.tuple(fc.constant(layout), fc.constantFrom(...layout.cells)));
}

const anyLayout = fc.oneof(arbitraryLayout({ holes: true }), arbitraryLayout({ holes: false }));

function isCell(layout: Layout, { row, col }: Position): boolean {
  return layout.cells.some((cell) => cell.row === row && cell.col === col);
}

/** The distance between the centres of two cells: 1 exactly for neighbours (see layout.ts). */
function distance(layout: Layout, a: Position, b: Position): number {
  const p = centre(a, layout.tiling);
  const q = centre(b, layout.tiling);
  return Math.hypot(p.x - q.x, p.y - q.y);
}

const key = ({ row, col }: Position): string => `${String(row)},${String(col)}`;

describe("roving focus", () => {
  it("stays on a cell of the board, never a hole, whatever the keys", async () => {
    await fc.assert(
      fc.property(
        withCell(anyLayout),
        fc.array(fc.constantFrom(...navigations), { maxLength: 40 }),
        ([layout, start], keys) => {
          keys.reduce<Position>((at, navigation) => {
            const next = navigate(at, navigation, layout);
            expect(next !== undefined && isCell(layout, next)).toBe(true);
            return next ?? at;
          }, start);
        },
      ),
    );
  });

  it("comes back with the opposite key", async () => {
    const opposites = [
      ["left", "right"],
      ["right", "left"],
      ["upAcross", "downAcross"],
      ["downAcross", "upAcross"],
      ["up", "down"],
      ["down", "up"],
    ] as const;
    await fc.assert(
      fc.property(
        withCell(anyLayout),
        fc.constantFrom(...opposites),
        ([layout, at], [there, back]) => {
          const moved = navigate(at, there, layout);
          if (moved === undefined) {
            throw new Error("a board with cells always has somewhere to go");
          }
          // Left and Right stay in the row; Up and Down come back when they stayed in the column
          // (rather than jumping to the nearest cell of a row with none in it); the other diagonal
          // of a hexagon is always a neighbour. On squares, Shift does nothing more.
          const across = there === "upAcross" || there === "downAcross";
          const vertical =
            there === "up" || there === "down" || (across && layout.tiling === "square");
          if (key(moved) !== key(at) && (!vertical || moved.col === at.col)) {
            expect(navigate(moved, back, layout)).toEqual(at);
          }
        },
      ),
    );
  });

  it("reaches every cell of the board from any cell", async () => {
    await fc.assert(
      fc.property(withCell(anyLayout), ([layout, start]) => {
        const seen = new Set([key(start)]);
        const frontier = [start];
        for (let at = frontier.pop(); at !== undefined; at = frontier.pop()) {
          for (const navigation of navigations) {
            const next = navigate(at, navigation, layout);
            if (next !== undefined && !seen.has(key(next))) {
              seen.add(key(next));
              frontier.push(next);
            }
          }
        }
        expect(seen.size).toBe(layout.cells.length);
      }),
    );
  });

  it("moves to exactly the neighbours on a full board: four on squares, six on hexagons", async () => {
    await fc.assert(
      fc.property(withCell(arbitraryLayout({ holes: false })), ([layout, at]) => {
        const reached = new Set(
          arrows
            .map((navigation) => navigate(at, navigation, layout))
            .filter((to): to is Position => to !== undefined && key(to) !== key(at))
            .map(key),
        );
        const neighbours = new Set(
          layout.cells.filter((cell) => Math.abs(distance(layout, at, cell) - 1) < 1e-9).map(key),
        );
        expect(reached).toEqual(neighbours);
      }),
    );
  });

  it("skips holes: Left and Right stay in the row, Up and Down go to the next row with cells", async () => {
    await fc.assert(
      fc.property(withCell(arbitraryLayout({ holes: true })), ([layout, at]) => {
        for (const navigation of ["left", "right", "rowStart", "rowEnd"] as const) {
          expect(navigate(at, navigation, layout)?.row).toBe(at.row);
        }
        for (const [navigation, sign] of [
          ["up", -1],
          ["down", 1],
        ] as const) {
          const to = navigate(at, navigation, layout);
          const rows = layout.rows.map((line) => line[0]?.row ?? 0);
          const ahead = rows.filter((row) => (row - at.row) * sign > 0);
          // The next row that has cells: none is passed over.
          const next = sign === 1 ? ahead[0] : ahead.at(-1);
          expect(to?.row).toBe(next ?? at.row);
        }
      }),
    );
  });

  it("brings any position, in a hole or outside the board, back onto a cell", async () => {
    await fc.assert(
      fc.property(
        anyLayout,
        fc.record({ row: fc.integer({ min: -3, max: 30 }), col: fc.integer({ min: -3, max: 30 }) }),
        fc.constantFrom(...navigations),
        (layout, at, navigation) => {
          const settled = settle(at, layout);
          expect(settled !== undefined && isCell(layout, settled)).toBe(true);
          const next = navigate(at, navigation, layout);
          expect(next !== undefined && isCell(layout, next)).toBe(true);
        },
      ),
    );
  });
});
