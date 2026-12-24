// The game tree of the analysis mode, as its panel shows it (docs/design/analysis-mode.md): pure
// data and functions, so that what the panel does is tested without a worker or a browser.
//
// A node is a position reached from the tree's origin, the position on the board, by a path of
// moves. The tree is filled from the study of the origin in the analysis worker: each step of the
// study ranks the origin's moves (`answered` at the origin), each with the line of moves expected
// after it, which gives the nodes along the line one child each, the next move of the line
// (`lined`); the player asks for the rest of a node's moves by expanding it, and the analyst asks
// the worker for them, one node at a time (`wanted`, `asked`, `answered`). A node's moves are
// asked again when the study has gone deeper than they were scored, so that the whole tree has
// the values of the deepest step; until the answer comes, what is known stays shown. A node is
// asked once per step of the study, even if its answer is shallower (the worker ran out of time
// before the study's depth), so that one slow node never holds up the others. A node the player
// no longer expands keeps no ranking from a shallower step: each step of the origin drops those,
// and the node shows the move its line expects, if a line passes through it.
//
// What a node shows (`shown`): an expanded node its best few moves, a run of equal moves grouped
// into one entry until it is opened (showing meanwhile what its first move shows); any other node
// the first of its known moves, the move its line expects, so that each move's line is drawn as a
// long branch and alternatives branch off it.
//
// The tree belongs to one position, numbered: an answer about another position, asked before the
// board moved on, is stale and ignored. When a move is made on the board, the tree is re-rooted at
// the node it leads to (`reroot`): what is known below that node is kept, marked as coming from
// the study of an earlier position (with decided scores counted from the new origin), and
// replaced as the new study reaches it.
//
// Merging an answer shares what did not change (`answered`, `lined`): a move whose score, line and
// board are the same keeps its object, so that the panel does not draw it again.

import type {
  Effect,
  Next,
  Player,
  Ranking,
  Score,
  Snapshot,
  Spread,
  TreePosition,
  Vertex,
} from "./engine";

/** How many entries of an expanded node are shown before "show all": its best few. */
export const BEST = 5;

/** A node: the moves from the tree's origin to it, in order. The origin is the empty path. */
export type Path = readonly Vertex[];

/** A path as a key of maps and sets, and in the ids of the panel's items. */
export function keyOf(path: Path): string {
  return path.join(" ");
}

/** The path a key stands for. */
function pathOf(key: string): Path {
  return key === "" ? [] : key.split(" ").map(Number);
}

/** A move as the panel shows it: its score, the position it leads to, and what it did. */
export interface MoveView {
  readonly vertex: Vertex;
  /** Its score for the viewer, at the depth of the ranking that gave it. */
  readonly score: Score;
  /** The board after the move. */
  readonly board: Snapshot;
  /** What follows it. */
  readonly next: Next;
  /** What it did. */
  readonly effect: Effect;
  /** The moves expected after it. */
  readonly line: readonly Vertex[];
  /** The spread of its replies, if measured. */
  readonly spread: Spread;
  /** The index of its run of equal scores among the node's moves, from 0 for the best. */
  readonly tie: number;
}

/** Where a node's known moves come from. */
export type Source =
  /** A ranking of all its moves, at `steps` steps of the study. */
  | { readonly kind: "ranking"; readonly steps: number }
  /**
   * The line of a move of the ancestor `from` (the key of its path), ranked: only the move
   * expected next.
   */
  | { readonly kind: "line"; readonly from: string }
  /** The study of an earlier position, before a move was made on the board: kept until replaced. */
  | { readonly kind: "earlier" };

/** What is known of a node's children. */
export type Children =
  /** Asked for, nothing known yet. */
  | { readonly kind: "waiting" }
  /**
   * Moves of the node's position, best first for `mover`, the player to move there: all of them,
   * or the one its line expects.
   */
  | {
      readonly kind: "ranked";
      readonly mover: Player;
      readonly moves: readonly MoveView[];
      readonly source: Source;
    }
  /** The analysis failed, and says why. */
  | { readonly kind: "failed"; readonly message: string };

/** Ranked children. */
export type Ranked = Extract<Children, { kind: "ranked" }>;

/** The tree as the panel shows it. */
export interface Tree {
  /** The number of the position the tree is of: an answer about another is stale. */
  readonly position: number;
  /** The steps of the study's deepest ranking of the origin; 0 before the first. */
  readonly steps: number;
  /** What is known of each node's children, by the key of its path. */
  readonly children: ReadonlyMap<string, Children>;
  /** The nodes that show their best few moves, not only their line, by key; the origin always. */
  readonly expanded: ReadonlySet<string>;
  /** The nodes that show all their moves, not only the best few, by key. */
  readonly all: ReadonlySet<string>;
  /** The runs of equal moves shown one by one, not as one entry, by `tieKey`. */
  readonly ties: ReadonlySet<string>;
  /** The nodes whose every move the player asked for, by key: expanded, shown all or focused. */
  readonly wants: ReadonlySet<string>;
  /** The nodes whose moves are asked for and not yet answered, by key. */
  readonly pending: ReadonlySet<string>;
  /**
   * The steps of the study when each node's moves were last asked for, by key: a node is asked
   * once per step, whatever depth its answer reached.
   */
  readonly tried: ReadonlyMap<string, number>;
  /** The node the panel is focused on: the origin, or a node zoomed into. */
  readonly focus: Path;
}

/** What the player does to the tree. */
export type Command =
  /** Shows the node's best few moves, asking for all of them if they are not known. */
  | { readonly kind: "expand"; readonly path: Path }
  /** Shows only the node's line. */
  | { readonly kind: "collapse"; readonly path: Path }
  /** Shows all the node's moves. */
  | { readonly kind: "showAll"; readonly path: Path }
  /** Shows the moves of the node's run of equal moves `tie` one by one. */
  | { readonly kind: "openTie"; readonly path: Path; readonly tie: number }
  /** Shows the node's run of equal moves `tie` as one entry again. */
  | { readonly kind: "closeTie"; readonly path: Path; readonly tie: number }
  /** Focuses the panel on the node, expanded. */
  | { readonly kind: "focus"; readonly path: Path };

/** The key of the run of equal moves `tie` of the node at `path`. */
export function tieKey(path: Path, tie: number): string {
  return `${keyOf(path)}#${String(tie)}`;
}

/** The tree of the position numbered `position`: its origin at the root, expanded, waiting. */
export function treeAt(position: number): Tree {
  return {
    position,
    steps: 0,
    children: new Map([[keyOf([]), { kind: "waiting" }]]),
    expanded: new Set([keyOf([])]),
    all: new Set(),
    ties: new Set(),
    wants: new Set(),
    pending: new Set(),
    tried: new Map(),
    focus: [],
  };
}

/** The node's parent: the path without its last move. Undefined for the origin. */
function parentOf(path: Path): Path | undefined {
  return path.length === 0 ? undefined : path.slice(0, -1);
}

/** The move that leads to the node, as its parent's children report it, if known. */
export function moveAt(tree: Tree, path: Path): MoveView | undefined {
  const parent = parentOf(path);
  const ranked = parent === undefined ? undefined : tree.children.get(keyOf(parent));
  return ranked?.kind === "ranked"
    ? ranked.moves.find((move) => move.vertex === path.at(-1))
    : undefined;
}

/** Whether someone is to move at the node, so that it has children: the origin always does. */
export function openable(tree: Tree, path: Path): boolean {
  return path.length === 0 || moveAt(tree, path)?.next.kind === "toMove";
}

/** An entry of what a node shows: one move, or a run of equal moves shown as one. */
export type Entry =
  | { readonly kind: "move"; readonly move: MoveView }
  | { readonly kind: "tie"; readonly tie: number; readonly moves: readonly MoveView[] };

/** What a node shows of its children. */
export interface Shown {
  /** Whether it shows its best few (or all) moves, or only its line. */
  readonly mode: "expanded" | "line";
  /** The entries shown, best first. */
  readonly entries: readonly Entry[];
  /** How many of its entries are hidden behind "show all". */
  readonly hidden: number;
}

/** The runs of equal moves of `moves`, in order, each as one entry if it has more than one move. */
function entriesOf(moves: readonly MoveView[]): readonly Entry[] {
  return moves.reduce<Entry[]>((entries, move) => {
    const last = entries.at(-1);
    const run = last === undefined ? undefined : last.kind === "move" ? last.move.tie : last.tie;
    if (last !== undefined && run === move.tie) {
      const moves = last.kind === "move" ? [last.move, move] : [...last.moves, move];
      return [...entries.slice(0, -1), { kind: "tie", tie: move.tie, moves }];
    }
    return [...entries, { kind: "move", move }];
  }, []);
}

/**
 * What the node at `path` shows of its children, known as `children`: if it is expanded, its best
 * few entries (all, once shown all), a run of equal moves as one entry; otherwise its first move,
 * the one its line expects. Nothing for a node whose moves are not known.
 */
export function shown(tree: Tree, path: Path, children: Children | undefined): Shown {
  if (children?.kind !== "ranked") {
    return { mode: "line", entries: [], hidden: 0 };
  }
  const key = keyOf(path);
  if (!tree.expanded.has(key)) {
    const first = children.moves[0];
    return {
      mode: "line",
      entries: first === undefined ? [] : [{ kind: "move", move: first }],
      hidden: 0,
    };
  }
  const entries = entriesOf(children.moves);
  const kept = tree.all.has(key) ? entries : entries.slice(0, BEST);
  return { mode: "expanded", entries: kept, hidden: entries.length - kept.length };
}

/**
 * Cells of the board pointed at from the panel: the cell of a move, or the cells of a run of
 * equal moves, and the player who makes them, whose colour lights them.
 */
export interface Hint {
  readonly vertices: readonly Vertex[];
  readonly mover: Player;
}

/**
 * A move suggested on the board: its cell, and the rank of its run of equal moves, from 1; no
 * rank when the best run is suggested alone because it is longer than the few ranked.
 */
export interface Suggestion {
  readonly vertex: Vertex;
  readonly rank: number | undefined;
}

/**
 * The moves of `moves` (best first) to suggest on the board: the best runs of equal moves, whole,
 * ranked 1, 2, … with no gap, as long as there are no more than `most` moves in all. A run is
 * never shown in part, since its moves are as good as each other and picking some would mislead;
 * so when the best run alone is longer than `most`, it is suggested whole and unranked (which
 * shows the moves that are worse), and when every move is as good as the others, nothing is.
 */
export function suggested(moves: readonly MoveView[], most = BEST): readonly Suggestion[] {
  const runs = entriesOf(moves).map((entry) =>
    entry.kind === "move" ? [entry.move] : entry.moves,
  );
  const [best] = runs;
  if (best === undefined || runs.length === 1) {
    return [];
  }
  if (best.length > most) {
    return best.map((move) => ({ vertex: move.vertex, rank: undefined }));
  }
  const kept = runs.reduce<{ readonly taken: (readonly MoveView[])[]; readonly full: boolean }>(
    ({ taken, full }, run) =>
      full || taken.flat().length + run.length > most
        ? { taken, full: true }
        : { taken: [...taken, run], full },
    { taken: [], full: false },
  ).taken;
  return kept.flatMap((run, index) =>
    run.map((move) => ({ vertex: move.vertex, rank: index + 1 })),
  );
}

/** `set` with `keys` added; `set` itself if it has them all. */
function adding(set: ReadonlySet<string>, keys: readonly string[]): ReadonlySet<string> {
  return keys.every((key) => set.has(key)) ? set : new Set([...set, ...keys]);
}

/** `set` without `key`; `set` itself if it does not have it. */
function removing(set: ReadonlySet<string>, key: string): ReadonlySet<string> {
  return set.has(key) ? new Set([...set].filter((kept) => kept !== key)) : set;
}

/**
 * Whether the node's moves should be asked for: none known, or fewer or older than wanted, and
 * not asked for already at the study's present step.
 */
function lacking(tree: Tree, key: string, children: Children | undefined): boolean {
  if ((tree.tried.get(key) ?? 0) >= tree.steps) {
    return false;
  }
  switch (children?.kind) {
    case undefined:
      return true;
    case "waiting":
    case "failed":
      return false;
    case "ranked":
      switch (children.source.kind) {
        case "line":
          return tree.wants.has(key);
        case "ranking":
          return tree.wants.has(key) && children.source.steps < tree.steps;
        case "earlier":
          return true;
      }
  }
}

/**
 * The next node to ask the moves of: the first node shown below the origin, in the panel's order
 * from the origin, that is expanded and open, not asked for already (neither waiting for its
 * answer nor answered since the study's last step), and whose moves are not known, are known only
 * from the study of an earlier position, or are wanted and known only from a line or from a
 * shallower step than the study's. Undefined once there is none, and before the study's first
 * step, which comes first. The origin is never asked for: the study's steps rank it.
 */
export function wanted(tree: Tree): Path | undefined {
  if (tree.steps === 0) {
    return undefined;
  }
  const visit = (path: Path): Path | undefined => {
    const key = keyOf(path);
    if (!openable(tree, path)) {
      return undefined;
    }
    const children = tree.children.get(key);
    if (
      path.length > 0 &&
      tree.expanded.has(key) &&
      !tree.pending.has(key) &&
      lacking(tree, key, children)
    ) {
      return path;
    }
    const moves = shown(tree, path, children).entries.flatMap((entry) => {
      switch (entry.kind) {
        case "move":
          return [entry.move];
        case "tie":
          // Closed, a run shows what its first move shows.
          return tree.ties.has(tieKey(path, entry.tie)) ? entry.moves : entry.moves.slice(0, 1);
      }
    });
    return moves.reduce<Path | undefined>(
      (found, move) => found ?? visit([...path, move.vertex]),
      undefined,
    );
  };
  return visit([]);
}

/**
 * `tree` once the moves of the node at `path` have been asked for, at the study's present step:
 * what is known stays shown.
 */
export function asked(tree: Tree, path: Path): Tree {
  const key = keyOf(path);
  return {
    ...tree,
    pending: adding(tree.pending, [key]),
    tried: new Map([...tree.tried, [key, tree.steps]]),
    children: tree.children.has(key)
      ? tree.children
      : new Map([...tree.children, [key, { kind: "waiting" }]]),
  };
}

/** The depth of the node whose key is `key`. */
function depthOf(key: string): number {
  return pathOf(key).length;
}

/** Whether two scores are the same. */
function sameScore(a: Score, b: Score): boolean {
  switch (a.kind) {
    case "won":
    case "lost":
      return b.kind === a.kind && b.moves === a.moves;
    case "estimate":
      return b.kind === "estimate" && b.value === a.value;
  }
}

/** Whether two spreads are the same. */
function sameSpread(a: Spread, b: Spread): boolean {
  switch (a.kind) {
    case "unmeasured":
      return b.kind === "unmeasured";
    case "measured":
      return b.kind === "measured" && sameScore(a.worst, b.worst) && sameScore(a.best, b.best);
  }
}

/** Whether two views of a move show the same. */
function sameMove(a: MoveView, b: MoveView): boolean {
  return (
    a.vertex === b.vertex &&
    a.tie === b.tie &&
    a.board === b.board &&
    sameScore(a.score, b.score) &&
    sameSpread(a.spread, b.spread) &&
    a.line.length === b.line.length &&
    a.line.every((vertex, index) => b.line[index] === vertex)
  );
}

/**
 * `fresh`, sharing with `known` what did not change: each move the same as before keeps its
 * object, and the moves keep their array if they all did, in order.
 */
function sharing(known: Children | undefined, fresh: Children): Children {
  if (known?.kind !== "ranked" || fresh.kind !== "ranked") {
    return fresh;
  }
  const moves = fresh.moves.map((move) => known.moves.find((old) => sameMove(old, move)) ?? move);
  const same =
    moves.length === known.moves.length &&
    moves.every((move, index) => known.moves[index] === move);
  return { ...fresh, moves: same ? known.moves : moves };
}

/**
 * The keys of the nodes whose known moves a ranking of the origin at `steps` steps makes stale:
 * the nodes not expanded whose moves come from a ranking at fewer steps or from the study of an
 * earlier position, and the nodes whose moves come from the line of one of those. (An expanded
 * node keeps its moves shown until they are asked for again.)
 */
function staleAt(tree: Tree, steps: number): ReadonlySet<string> {
  const old = new Set(
    [...tree.children].flatMap(([key, known]) =>
      key !== keyOf([]) &&
      !tree.expanded.has(key) &&
      known.kind === "ranked" &&
      (known.source.kind === "earlier" ||
        (known.source.kind === "ranking" && known.source.steps < steps))
        ? [key]
        : [],
    ),
  );
  const lines = [...tree.children].flatMap(([key, known]) =>
    known.kind === "ranked" && known.source.kind === "line" && old.has(known.source.from)
      ? [key]
      : [],
  );
  return new Set([...old, ...lines]);
}

/**
 * `tree` once the moves of the node at `path` of the position numbered `position` are known:
 * unchanged if that is not the tree's position (a stale answer). A ranking drops the children
 * that its node's earlier lines gave (its own lines give them again, through `lined`); a ranking
 * of the origin sets the tree's steps, and drops what it makes stale (`staleAt`).
 */
export function answered(tree: Tree, position: number, path: Path, children: Children): Tree {
  if (position !== tree.position) {
    return tree;
  }
  const key = keyOf(path);
  const ranking = children.kind === "ranked" && children.source.kind === "ranking";
  const steps =
    path.length === 0 && children.kind === "ranked" && children.source.kind === "ranking"
      ? children.source.steps
      : tree.steps;
  const stale = path.length === 0 && ranking ? staleAt(tree, steps) : new Set<string>();
  const kept = ranking
    ? [...tree.children].filter(
        ([node, known]) =>
          !stale.has(node) &&
          !(known.kind === "ranked" && known.source.kind === "line" && known.source.from === key),
      )
    : [...tree.children];
  return {
    ...tree,
    steps,
    pending: removing(tree.pending, key),
    children: new Map([
      ...kept.filter(([node]) => node !== key),
      [key, sharing(tree.children.get(key), children)],
    ]),
  };
}

/**
 * `tree` once a line gives the node at `path` of the position numbered `position` the move
 * expected there, `children`: unchanged if that is not the tree's position, if the node's moves
 * are known from a ranking, which says more, or from the line of a nearer ancestor, which was
 * searched from closer.
 */
export function lined(tree: Tree, position: number, path: Path, children: Children): Tree {
  const key = keyOf(path);
  const known = tree.children.get(key);
  const nearer = (source: Source): boolean => {
    switch (source.kind) {
      case "ranking":
        return true;
      case "line":
        return (
          children.kind === "ranked" &&
          children.source.kind === "line" &&
          depthOf(source.from) > depthOf(children.source.from)
        );
      case "earlier":
        return false;
    }
  };
  if (position !== tree.position || (known?.kind === "ranked" && nearer(known.source))) {
    return tree;
  }
  return { ...tree, children: new Map([...tree.children, [key, sharing(known, children)]]) };
}

/** The view of the move `vertex` from the node at `path`, from the position it leads to. */
function viewOf(
  path: Path,
  vertex: Vertex,
  score: Score,
  line: readonly Vertex[],
  spread: Spread,
  tie: number,
  lookup: (path: Path) => TreePosition | undefined,
): MoveView | undefined {
  const position = lookup([...path, vertex]);
  return position === undefined
    ? undefined
    : {
        vertex,
        score,
        board: position.board,
        next: position.next,
        effect: position.effect,
        line,
        spread,
        tie,
      };
}

/**
 * What the study's `ranking` of the node at `path`, at `steps` steps, says of the tree: the
 * node's children, and the child each node along each move's line gets from the line, by path.
 * `lookup` gives the positions the study reported; a move whose position it does not know (which
 * the study never does) is left out.
 */
export function fromRanking(
  path: Path,
  ranking: Ranking,
  steps: number,
  lookup: (path: Path) => TreePosition | undefined,
): {
  readonly node: Children;
  readonly lines: readonly { readonly path: Path; readonly children: Children }[];
} {
  const moves = ranking.ties.flatMap((tie, index) =>
    tie.moves.flatMap((move) => {
      const view = viewOf(path, move.vertex, move.score, move.line, move.spread, index, lookup);
      return view === undefined ? [] : [{ view, move }];
    }),
  );
  const lines = moves.flatMap(({ move }) =>
    move.line.flatMap((vertex, index) => {
      const node = [...path, move.vertex, ...move.line.slice(0, index)];
      const at = lookup(node);
      const view = viewOf(
        node,
        vertex,
        move.score,
        move.line.slice(index + 1),
        { kind: "unmeasured" },
        0,
        lookup,
      );
      return at?.next.kind === "toMove" && view !== undefined
        ? [
            {
              path: node,
              children: {
                kind: "ranked",
                mover: at.next.player,
                moves: [view],
                source: { kind: "line", from: keyOf(path) },
              } satisfies Children,
            },
          ]
        : [];
    }),
  );
  return {
    node: {
      kind: "ranked",
      mover: ranking.mover,
      moves: moves.map(({ view }) => view),
      source: { kind: "ranking", steps },
    },
    lines,
  };
}

/** `tree` after the player's `command`. */
export function apply(tree: Tree, command: Command): Tree {
  const key = keyOf(command.path);
  const wanting = command.path.length > 0 ? [key] : [];
  switch (command.kind) {
    case "expand":
      return openable(tree, command.path)
        ? {
            ...tree,
            expanded: adding(tree.expanded, [key]),
            wants: adding(tree.wants, wanting),
          }
        : tree;
    case "collapse":
      // The origin always shows its best moves.
      return command.path.length === 0 ? tree : { ...tree, expanded: removing(tree.expanded, key) };
    case "showAll":
      return { ...tree, all: adding(tree.all, [key]), wants: adding(tree.wants, wanting) };
    case "openTie":
      return { ...tree, ties: adding(tree.ties, [tieKey(command.path, command.tie)]) };
    case "closeTie":
      return { ...tree, ties: removing(tree.ties, tieKey(command.path, command.tie)) };
    case "focus":
      return openable(tree, command.path)
        ? {
            ...tree,
            focus: command.path,
            expanded: adding(tree.expanded, [key]),
            wants: adding(tree.wants, wanting),
          }
        : tree;
  }
}

/** The tree with the position number `position`, as when its study is started. */
function renumbered(tree: Tree, position: number): Tree {
  return tree.position === position
    ? tree
    : { ...tree, position, pending: new Set(), tried: new Map() };
}

/**
 * The tree of the position numbered `position` that `moves` lead to from `tree`'s origin, made on
 * the board: what is known below the node they lead to is kept, now relative to it (decided
 * scores counted from it), and marked as coming from the study of an earlier position
 * (`earlier`); so are the nodes expanded, shown all or focused below it. Nothing is pending or
 * tried, and the study's steps start again from 0. The new origin waits for its moves if none are
 * known.
 */
export function reroot(tree: Tree, moves: Path, position: number): Tree {
  return moves.length === 0 ? renumbered(tree, position) : keptBelow(tree, moves, position);
}

/**
 * The tree of an earlier position, kept when the board moved on from it, numbered `position` as
 * that position is on the board again (moves were taken back): what it knew is kept, marked as
 * coming from the study of an earlier position (`earlier`), until the new study replaces it, with
 * what was opened; the focus goes back to the origin. Nothing is pending or tried, and the study's
 * steps start again from 0, as after `reroot`.
 */
export function revisit(tree: Tree, position: number): Tree {
  return { ...keptBelow(tree, [], position), focus: [] };
}

/**
 * What `reroot` and `revisit` keep of `tree`: the nodes below the node `moves` lead to, from it,
 * marked `earlier`, for the position numbered `position`.
 */
function keptBelow(tree: Tree, moves: Path, position: number): Tree {
  const under = (key: string): string | undefined => {
    const path = pathOf(key);
    return moves.every((vertex, index) => path[index] === vertex)
      ? keyOf(path.slice(moves.length))
      : undefined;
  };
  const rekeyed = (set: ReadonlySet<string>): ReadonlySet<string> =>
    new Set(
      [...set].flatMap((key) => {
        const kept = under(key);
        return kept === undefined ? [] : [kept];
      }),
    );
  const children = new Map(
    [...tree.children].flatMap(([key, known]): [string, Children][] => {
      const kept = under(key);
      return kept === undefined || known.kind !== "ranked"
        ? []
        : [
            [
              kept,
              {
                ...known,
                moves:
                  moves.length > 0 &&
                  known.moves.some((move) => sooner(move, moves.length) !== move)
                    ? known.moves.map((move) => sooner(move, moves.length))
                    : known.moves,
                source: { kind: "earlier" },
              },
            ],
          ];
    }),
  );
  const tied = new Set(
    [...tree.ties].flatMap((key) => {
      const [node = "", tie = ""] = key.split("#");
      const kept = under(node);
      return kept === undefined ? [] : [`${kept}#${tie}`];
    }),
  );
  const focus = under(keyOf(tree.focus));
  return {
    position,
    steps: 0,
    children: children.has(keyOf([]))
      ? children
      : new Map([...children, [keyOf([]), { kind: "waiting" }]]),
    expanded: adding(rekeyed(tree.expanded), [keyOf([])]),
    all: rekeyed(tree.all),
    ties: tied,
    wants: rekeyed(tree.wants),
    pending: new Set(),
    tried: new Map(),
    focus: focus === undefined ? [] : pathOf(focus),
  };
}

/**
 * A decided score counted from a node `by` moves further on: a decided score counts the moves
 * from the tree's origin, so after a re-rooting it is that many moves sooner (never below 1, as
 * a move kept is below the new origin, and decided no sooner than it is made).
 */
function soonerScore(score: Score, by: number): Score {
  switch (score.kind) {
    case "won":
    case "lost":
      return { kind: score.kind, moves: Math.max(1, score.moves - by) };
    case "estimate":
      return score;
  }
}

/**
 * A move's view, its decided scores counted from a node `by` moves further on: the same object if
 * it has none, so that the panel does not draw it again.
 */
function sooner(move: MoveView, by: number): MoveView {
  const decided = (score: Score): boolean => score.kind !== "estimate";
  const spread = move.spread;
  if (
    !decided(move.score) &&
    (spread.kind === "unmeasured" || (!decided(spread.worst) && !decided(spread.best)))
  ) {
    return move;
  }
  return {
    ...move,
    score: soonerScore(move.score, by),
    spread:
      spread.kind === "measured"
        ? {
            kind: "measured",
            worst: soonerScore(spread.worst, by),
            best: soonerScore(spread.best, by),
          }
        : spread,
  };
}
