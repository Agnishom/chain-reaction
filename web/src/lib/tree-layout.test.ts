import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitraryCommands, played } from "./analysis-tree.test-support";
import {
  type Box,
  GAP,
  ROOT_GAP,
  type View,
  ZOOM,
  branchWidth,
  cardsFor,
  centredOn,
  curve,
  inView,
  kept,
  layout,
  onScreen,
  revealing,
  zoomed,
} from "./tree-layout";
import { outline } from "./tree-outline";

const CARDS = cardsFor(5, 5);

/** Whether two boxes overlap, more than touching. */
function overlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

describe("the drawing of the analysis tree", () => {
  it(
    "puts every card in its own place, a node level with its first move one column to its " +
      "right, so that a line is drawn straight; a run's moves in its own column, below it",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, fc.integer({ min: 2, max: 12 }), (commands, rows) => {
          const cards = cardsFor(5, rows);
          const items = outline(played(commands));
          const drawing = layout(items, cards);
          expect(drawing.placed.map((placed) => placed.item)).toEqual(items);
          const boxes = [drawing.root, ...drawing.placed.map((placed) => placed.box)];
          boxes.forEach((box, i) => {
            boxes.slice(i + 1).forEach((other) => {
              expect(overlap(box, other)).toBe(false);
            });
            expect(box.x + box.width).toBeLessThanOrEqual(drawing.bounds.width);
            expect(box.y + box.height).toBeLessThanOrEqual(drawing.bounds.height);
          });
          const boxOf = (id: string | undefined): Box | undefined =>
            id === undefined
              ? drawing.root
              : drawing.placed.find((placed) => placed.item.id === id)?.box;
          for (const { item, box } of drawing.placed) {
            const parent = items.find((other) => other.id === item.parent);
            const parentBox = boxOf(item.parent);
            if (parentBox === undefined) {
              throw new Error("a card's parent is drawn");
            }
            if (parent?.kind === "tie" && parent.open) {
              // A run's moves stand in its column, below its header.
              expect(box.x).toBe(parentBox.x);
              expect(box.y).toBeGreaterThan(parentBox.y);
            } else {
              expect(box.x).toBe(
                parentBox.x + parentBox.width + (item.parent === undefined ? ROOT_GAP : GAP.x),
              );
            }
            const first = items.find((other) => other.parent === item.id);
            const firstBox = boxOf(first?.id);
            if (first !== undefined && firstBox !== undefined && item.kind !== "tie") {
              expect(firstBox.y).toBe(box.y);
            }
          }
          // A branch to every move and every closed run, from its node.
          expect(drawing.branches.map((branch) => branch.id).sort()).toEqual(
            items
              .filter((item) => item.kind === "move" || (item.kind === "tie" && !item.open))
              .map((item) => item.id)
              .sort(),
          );
        }),
      );
    },
  );

  it("makes branches thinner for worse moves, down to a floor, and curves them between ends", () => {
    const widths = Array.from({ length: 6 }, (_, rank) => branchWidth(rank));
    widths.slice(1).forEach((width, rank) => {
      expect(width).toBeLessThanOrEqual(widths[rank] ?? Infinity);
      expect(width).toBeGreaterThan(1);
    });
    expect(curve({ x: 0, y: 10 }, { x: 40, y: 50 })).toBe(
      "M0.0 10.0C20.0 10.0 20.0 50.0 40.0 50.0",
    );
  });

  it("makes cards taller for taller boards, within limits, and never shorter than their words", () => {
    const heights = [2, 4, 6, 9, 12, 20].map((rows) => cardsFor(6, rows).card.height);
    heights.slice(1).forEach((height, index) => {
      expect(height).toBeGreaterThanOrEqual(heights[index] ?? 0);
    });
    expect(Math.min(...heights)).toBeGreaterThanOrEqual(96);
    expect(cardsFor(6, 9).root.height).toBe(cardsFor(6, 9).card.height);
  });
});

const arbitraryView: fc.Arbitrary<View> = fc.record({
  x: fc.integer({ min: -2000, max: 2000 }),
  y: fc.integer({ min: -2000, max: 2000 }),
  scale: fc.double({ min: ZOOM.min, max: ZOOM.max, noNaN: true }),
});
const arbitraryBox: fc.Arbitrary<Box> = fc.record({
  x: fc.integer({ min: 0, max: 3000 }),
  y: fc.integer({ min: 0, max: 3000 }),
  width: fc.integer({ min: 10, max: 200 }),
  height: fc.integer({ min: 10, max: 200 }),
});
const arbitraryPanel = fc.record({
  x: fc.integer({ min: 240, max: 900 }),
  y: fc.integer({ min: 160, max: 900 }),
});

describe("the view of the analysis tree", () => {
  it("zooms about a point, which stays where it is, within the limits", async () => {
    await fc.assert(
      fc.property(
        arbitraryView,
        fc.double({ min: 0.2, max: 5, noNaN: true }),
        arbitraryPanel,
        (view, factor, at) => {
          const next = zoomed(view, factor, at);
          expect(next.scale).toBeGreaterThanOrEqual(ZOOM.min);
          expect(next.scale).toBeLessThanOrEqual(ZOOM.max);
          // The point of the drawing under `at` is still under it.
          const under = { x: (at.x - view.x) / view.scale, y: (at.y - view.y) / view.scale };
          expect(under.x * next.scale + next.x).toBeCloseTo(at.x, 6);
          expect(under.y * next.scale + next.y).toBeCloseTo(at.y, 6);
        },
      ),
    );
  });

  it("brings a card into view by the least move, not at all if it is in view, and then it is", async () => {
    await fc.assert(
      fc.property(arbitraryView, arbitraryBox, arbitraryPanel, (view, box, panel) => {
        const next = revealing(view, box, panel);
        const shown = onScreen(box, next);
        expect(next.scale).toBe(view.scale);
        const fits = (size: number, room: number) => size + 24 <= room;
        // Within the pad, but for a move of less than half a pixel, which is not made.
        const slack = 0.5 + 1e-9;
        if (fits(shown.width, panel.x)) {
          expect(shown.x).toBeGreaterThanOrEqual(12 - slack);
          expect(shown.x + shown.width).toBeLessThanOrEqual(panel.x - 12 + slack);
        }
        if (fits(shown.height, panel.y)) {
          expect(shown.y).toBeGreaterThanOrEqual(12 - slack);
          expect(shown.y + shown.height).toBeLessThanOrEqual(panel.y - 12 + slack);
        }
        expect(revealing(next, box, panel)).toBe(next);
        expect(inView(box, next, panel, 0)).toBe(true);
      }),
    );
  });

  it("centres a card at the anchor asked", async () => {
    await fc.assert(
      fc.property(arbitraryBox, arbitraryPanel, (box, panel) => {
        const view = centredOn(box, panel, 0.8, { x: 0.35, y: 0.4 });
        const shown = onScreen(box, view);
        expect(shown.x + shown.width / 2).toBeCloseTo(panel.x * 0.35, 6);
        expect(shown.y + shown.height / 2).toBeCloseTo(panel.y * 0.4, 6);
      }),
    );
  });

  it("never pans the drawing out of the panel: some of it always stays in view", async () => {
    await fc.assert(
      fc.property(arbitraryView, arbitraryBox, arbitraryPanel, (view, bounds, panel) => {
        const next = kept(view, bounds, panel);
        const shown = onScreen(bounds, next);
        const keep = (size: number) => Math.min(80, size) - 1e-9;
        expect(
          Math.min(shown.x + shown.width, panel.x) - Math.max(shown.x, 0),
        ).toBeGreaterThanOrEqual(Math.min(keep(shown.width), panel.x));
        expect(
          Math.min(shown.y + shown.height, panel.y) - Math.max(shown.y, 0),
        ).toBeGreaterThanOrEqual(Math.min(keep(shown.height), panel.y));
        // A view that keeps enough in view is left as it is.
        const again = kept(next, bounds, panel);
        expect(again.x).toBeCloseTo(next.x, 6);
        expect(again.y).toBeCloseTo(next.y, 6);
      }),
    );
  });

  it("says a card is in view exactly when it is within the margin of the panel", async () => {
    await fc.assert(
      fc.property(arbitraryView, arbitraryBox, arbitraryPanel, (view, box, panel) => {
        const shown = onScreen(box, view);
        const within =
          shown.x + shown.width >= -50 &&
          shown.x <= panel.x + 50 &&
          shown.y + shown.height >= -50 &&
          shown.y <= panel.y + 50;
        expect(inView(box, view, panel, 50)).toBe(within);
      }),
    );
  });

  it("lays out the default cards", () => {
    expect(layout([], CARDS).bounds).toEqual({ x: 0, y: 0, ...CARDS.root });
  });
});
