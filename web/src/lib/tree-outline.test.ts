import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  type Command,
  type Tree,
  apply,
  asked,
  answered,
  keyOf,
  moveAt,
  tieKey,
  wanted,
} from "./analysis-tree";
import { arbitraryCommands, commandOn, played, ranking } from "./analysis-tree.test-support";
import { type Item, keyAction, moveId, outline, refocus, trail } from "./tree-outline";

describe("the outline of the analysis tree", () => {
  it(
    "lists each item once, after its parent and one level below it, with its place among its " +
      "siblings; a move as its parent's children report it",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, (commands) => {
          const tree = played(commands);
          const items = outline(tree);
          const ids = items.map((item) => item.id);
          expect(new Set(ids).size).toBe(ids.length);
          items.forEach((item, index) => {
            const parent = items.findIndex((other) => other.id === item.parent);
            if (item.parent === undefined) {
              expect(item.level).toBe(1);
            } else {
              expect(parent).toBeGreaterThanOrEqual(0);
              expect(parent).toBeLessThan(index);
              expect(item.level).toBe((items[parent]?.level ?? 0) + 1);
            }
            const siblings = items.filter((other) => other.parent === item.parent);
            expect(item.setsize).toBe(siblings.length);
            expect(siblings[item.posinset - 1]?.id).toBe(item.id);
            switch (item.kind) {
              case "move":
                expect(item.move).toBe(moveAt(tree, item.path));
                expect(item.id).toBe(moveId(item.path));
                break;
              case "tie":
                expect(item.moves.length).toBeGreaterThan(1);
                // Its children: its moves once opened, otherwise what its first move shows.
                {
                  const children = items.filter((other) => other.parent === item.id);
                  expect(tree.ties.has(tieKey(item.path, item.tie))).toBe(item.open);
                  if (item.open) {
                    expect(children.map((child) => keyOf(child.path))).toEqual(
                      item.moves.map((move) => keyOf([...item.path, move.vertex])),
                    );
                  } else {
                    const first = [...item.path, item.moves[0]?.vertex ?? -1];
                    for (const child of children) {
                      expect(child.path.slice(0, first.length)).toEqual(first);
                    }
                  }
                }
                break;
              case "more":
                expect(item.hidden).toBeGreaterThan(0);
                expect(item.posinset).toBe(item.setsize);
                break;
            }
          });
        }),
      );
    },
  );

  it("draws the trail from the position on the board to the focus, through each move", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        const tree = played(commands);
        const target = commandOn(tree, pick, "focus").path;
        const focused = apply(tree, { kind: "focus", path: target });
        const crumbs = trail(focused);
        expect(crumbs.map((crumb) => crumb.path)).toEqual(
          Array.from({ length: focused.focus.length + 1 }, (_, length) =>
            focused.focus.slice(0, length),
          ),
        );
        expect(crumbs[0]?.move).toBeUndefined();
        for (const crumb of crumbs.slice(1)) {
          expect(crumb.move?.vertex).toBe(crumb.path.at(-1));
        }
      }),
    );
  });
});

describe("the keys of the analysis tree", () => {
  it("follow the WAI-ARIA tree pattern", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        const tree = played(commands);
        const items = outline(tree);
        const index = pick % items.length;
        const item = items[index];
        if (item === undefined) {
          return;
        }
        const press = (key: string) => keyAction(items, item.id, key);
        const next = items[index + 1];
        expect(press("ArrowDown")).toEqual(next === undefined ? {} : { to: next.id });
        expect(press("ArrowUp")).toEqual(
          items[index - 1] === undefined ? {} : { to: items[index - 1]?.id },
        );
        expect(press("Home")).toEqual({ to: items[0]?.id });
        expect(press("End")).toEqual({ to: items.at(-1)?.id });
        expect(press("x")).toBeUndefined();
        const toParent = item.parent === undefined ? {} : { to: item.parent };
        const toChild = next?.parent === item.id ? { to: next.id } : {};
        const tree_ = (command: Command) => ({ command: { kind: "tree", command } });
        switch (item.kind) {
          case "more":
            expect(press("Enter")).toEqual(tree_({ kind: "showAll", path: item.path }));
            expect(press("ArrowLeft")).toEqual(toParent);
            expect(press("ArrowRight")).toEqual({});
            expect(press("f")).toEqual({});
            expect(press("p")).toEqual({});
            break;
          case "tie": {
            const flip = tree_({
              kind: item.open ? "closeTie" : "openTie",
              path: item.path,
              tie: item.tie,
            });
            expect(press("Enter")).toEqual(flip);
            expect(press("ArrowRight")).toEqual(item.open ? toChild : flip);
            expect(press("ArrowLeft")).toEqual(item.open ? flip : toParent);
            // P plays the first of a run of the position's moves, the search's choice among them.
            expect(press("p")).toEqual(
              item.path.length === 0
                ? { command: { kind: "play", path: [item.moves[0]?.vertex] } }
                : {},
            );
            break;
          }
          case "move":
            if (!item.openable) {
              expect(press("Enter")).toEqual({});
              expect(press("ArrowRight")).toEqual({});
              expect(press("ArrowLeft")).toEqual(toParent);
              expect(press("F")).toEqual({});
            } else if (item.mode === "expanded") {
              expect(press("Enter")).toEqual(tree_({ kind: "collapse", path: item.path }));
              expect(press("ArrowLeft")).toEqual(tree_({ kind: "collapse", path: item.path }));
              expect(press("ArrowRight")).toEqual(toChild);
              expect(press("F")).toEqual(tree_({ kind: "focus", path: item.path }));
            } else {
              expect(press("Enter")).toEqual(tree_({ kind: "expand", path: item.path }));
              expect(press("ArrowRight")).toEqual(tree_({ kind: "expand", path: item.path }));
              expect(press("ArrowLeft")).toEqual(toParent);
              expect(press("f")).toEqual(tree_({ kind: "focus", path: item.path }));
            }
            // P plays the moves of the position, and only them.
            expect(press("P")).toEqual(
              item.path.length === 1 ? { command: { kind: "play", path: item.path } } : {},
            );
            break;
        }
        // Where the focus goes is an item shown.
        for (const key of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]) {
          const to = press(key)?.to;
          if (to !== undefined) {
            expect(items.some((other) => other.id === to)).toBe(true);
          }
        }
      }),
    );
  });
});

/**
 * The trees the panel shows after `command` on `tree`, as the analyst does it: the command, with
 * the node it then wants asked for, then each answer in turn, with the next node asked for.
 */
function afterCommand(tree: Tree, command: Command): readonly Tree[] {
  const shown: Tree[] = [];
  let current = apply(tree, command);
  for (let path = wanted(current); ; path = wanted(current)) {
    shown.push(path === undefined ? current : asked(current, path));
    if (path === undefined) {
      return shown;
    }
    current = answered(asked(current, path), current.position, path, ranking(path));
    expect(shown.length).toBeLessThan(500);
  }
}

describe("the keyboard focus in the analysis tree", () => {
  it(
    "stays where it still is shown, and otherwise goes to an item shown, whatever the player " +
      "does, as the answers come: it is never dropped",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, fc.nat(), (commands, at) => {
          let tree = played([]);
          for (const { pick, kind } of commands) {
            const items = outline(tree);
            let spot: string | undefined = items[at % items.length]?.id;
            const shown = afterCommand(tree, commandOn(tree, pick, kind));
            let before: readonly Item[] = items;
            for (const after of shown) {
              const now = outline(after);
              const to = refocus(before, now, true, spot);
              expect(to === undefined).toBe(
                spot !== undefined && now.some((item) => item.id === spot),
              );
              if (to !== undefined) {
                expect(to.kind).toBe(now.length === 0 ? "waiting" : "item");
                if (to.kind === "item") {
                  expect(now.some((item) => item.id === to.id)).toBe(true);
                  spot = to.id;
                }
              }
              before = now;
            }
            tree = shown.at(-1) ?? tree;
          }
        }),
      );
    },
  );

  it('goes from a "show all" to the first entry it shows, and after a move to the first item', async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        const tree = played(commands);
        const items = outline(tree);
        const mores = items.filter((item) => item.kind === "more");
        const more = mores[pick % Math.max(mores.length, 1)];
        if (more !== undefined) {
          const after = outline(apply(tree, { kind: "showAll", path: more.path }));
          const to = refocus(items, after, true, more.id);
          expect(to).toEqual({ kind: "item", id: after[items.indexOf(more)]?.id });
          // Where the "show all" was is the first entry it showed: a sibling, after the others.
          const landed = after.find((item) => to?.kind === "item" && item.id === to.id);
          expect(landed?.parent).toBe(more.parent);
          expect(landed?.posinset).toBe(more.posinset);
        }
        expect(refocus(items, items, false, "nothing")).toEqual(
          items[0] === undefined ? { kind: "waiting" } : { kind: "item", id: items[0].id },
        );
        expect(keyOf([])).toBe("");
      }),
    );
  });
});
