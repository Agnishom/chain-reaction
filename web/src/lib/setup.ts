// The start screen's setup: the choices it offers, how a change of one choice carries to the
// others, and the setup as text, the form in which the start screen keeps its last choices in the
// browser's storage (see `kept-setup.ts`). The URL carries no setup.
//
// The text is untrusted input, as in `rows=9&cols=6&players=2&board=holes&holes=4,31&rule=
// fixedHorizon&moves=40`. It is parsed once, field by field: a field that is missing or invalid
// takes its default, and the engine (through `BoardOracle`) decides which boards and horizons are
// valid. Every setup this module returns is *offered*: its end rule is available for its number
// of players (`unavailability`), its board is one the engine accepts, and a fixed horizon is
// within the board's bounds. See docs/design/boards.md and docs/design/end-rules.md.

import type { Board, Bounds, EndRule, Setup, SetupLimits } from "./engine";

/** The fields of a setup that are numbers within the limits. */
const FIELDS = ["rows", "cols", "players"] as const satisfies readonly (keyof Setup &
  keyof SetupLimits)[];

/** A field of a setup that is a number within the limits. */
export type SetupField = (typeof FIELDS)[number];

/** The keys of `record`, in order: a list of every case of `K`, checked by the type of `record`. */
function every<K extends string>(record: Record<K, null>): readonly K[] {
  // The keys of a `Record<K, null>` are exactly the `K`s.
  return Object.keys(record) as K[];
}

/** Every kind of board, in the order the start screen offers them. */
export const BOARD_KINDS = every<Board["kind"]>({ classic: null, holes: null, hexagon: null });

/** Every kind of end rule, in the order the start screen offers them; the default first. */
export const RULE_KINDS = every<EndRule["kind"]>({
  elimination: null,
  mostChips: null,
  oneOwner: null,
  fixedHorizon: null,
  misere: null,
});

/** The fixed horizons a board allows, and the one to offer first. */
export interface Horizons {
  readonly moves: Bounds;
  readonly suggested: number;
}

/** What choosing a setup asks of the engine about boards. */
export interface BoardOracle {
  /** The random board of a size drawn by `seed` (a grid with holes), if the size is allowed. */
  readonly random: (rows: number, cols: number, seed: number) => Board | undefined;
  /** The horizons a board allows; undefined if the engine rejects the board. */
  readonly horizons: (rows: number, cols: number, board: Board) => Horizons | undefined;
}

/** Why an end rule is not offered for a number of players. */
export type Unavailability = "needsThreePlayers" | "twoPlayersOnly";

/**
 * Why the rule of kind `rule` is not offered for `players` players, if it is not: One owner is
 * the same game as Elimination with two players, and Misère has no fair winner with more.
 */
export function unavailability(rule: EndRule["kind"], players: number): Unavailability | undefined {
  switch (rule) {
    case "oneOwner":
      return players < 3 ? "needsThreePlayers" : undefined;
    case "misere":
      return players > 2 ? "twoPlayersOnly" : undefined;
    case "elimination":
    case "mostChips":
    case "fixedHorizon":
      return undefined;
  }
}

/** The rule that a rule unavailable for the players falls back to: the default rule. */
export const FALLBACK_RULE: EndRule = { kind: "elimination" };

/** `value` within `bounds`. */
function within(value: number, { min, max }: Bounds): number {
  return Math.min(max, Math.max(min, value));
}

/**
 * `setup` made offered, if its board is accepted: a rule unavailable for its players becomes
 * the fallback, and a fixed horizon is brought within its board's bounds.
 */
function offered(setup: Setup, boards: BoardOracle): Setup {
  const { endRule: rule } = setup;
  if (unavailability(rule.kind, setup.players) !== undefined) {
    return { ...setup, endRule: FALLBACK_RULE };
  }
  switch (rule.kind) {
    case "fixedHorizon": {
      const horizons = boards.horizons(setup.rows, setup.cols, setup.board);
      return horizons === undefined
        ? setup
        : {
            ...setup,
            endRule: { kind: "fixedHorizon", moves: within(rule.moves, horizons.moves) },
          };
    }
    case "elimination":
    case "mostChips":
    case "oneOwner":
    case "misere":
      return setup;
  }
}

/**
 * The rule of kind `rule` as `setup` would take it: a fixed horizon keeps its moves, or starts at
 * the suggested number.
 */
export function ruleOfKind(setup: Setup, rule: EndRule["kind"], boards: BoardOracle): EndRule {
  switch (rule) {
    case "fixedHorizon": {
      const moves =
        setup.endRule.kind === "fixedHorizon"
          ? setup.endRule.moves
          : (boards.horizons(setup.rows, setup.cols, setup.board)?.suggested ??
            setup.rows * setup.cols);
      return { kind: rule, moves };
    }
    case "elimination":
    case "mostChips":
    case "oneOwner":
    case "misere":
      return { kind: rule };
  }
}

/** `setup` with `field` moved by `delta`, but no further than its limits. */
export function adjust(setup: Setup, field: SetupField, delta: number, limits: SetupLimits): Setup {
  return { ...setup, [field]: within(setup[field] + delta, limits[field]) };
}

/** A change of one choice on the start screen. */
export type Change =
  /** A number moved by `delta`. */
  | { readonly kind: "step"; readonly field: SetupField; readonly delta: number }
  /** The kind of board chosen; a random board is drawn afresh. */
  | { readonly kind: "board"; readonly board: Board["kind"] }
  /** The kind of end rule chosen; a fixed horizon starts at the suggested number of moves. */
  | { readonly kind: "rule"; readonly rule: EndRule["kind"] }
  /** The number of moves of a fixed horizon. */
  | { readonly kind: "horizon"; readonly moves: number };

/** What `choose` needs besides the setup and the change. */
export interface Choosing {
  readonly limits: SetupLimits;
  readonly boards: BoardOracle;
  /** The seed of a random board, drawn by the caller: the engine has no hidden randomness. */
  readonly seed: number;
}

/** The random board of `setup`'s size drawn by `seed`, or the classic board if there is none. */
function randomBoard(setup: Setup, { boards, seed }: Choosing): Board {
  return boards.random(setup.rows, setup.cols, seed) ?? { kind: "classic" };
}

/**
 * The setup after `change` to `setup`, offered. A random board is drawn again when the size
 * changes, since its holes belong to its size. A rule that the new number of players does not
 * allow falls back to `FALLBACK_RULE`; a rule chosen that the players do not allow is ignored.
 */
export function choose(setup: Setup, change: Change, choosing: Choosing): Setup {
  const { limits, boards } = choosing;
  switch (change.kind) {
    case "step": {
      const next = adjust(setup, change.field, change.delta, limits);
      const resized = next.rows !== setup.rows || next.cols !== setup.cols;
      const board =
        resized && next.board.kind === "holes" ? randomBoard(next, choosing) : next.board;
      return offered({ ...next, board }, boards);
    }
    case "board": {
      const board = ((): Board => {
        switch (change.board) {
          case "classic":
            return { kind: "classic" };
          case "hexagon":
            return { kind: "hexagon" };
          case "holes":
            return randomBoard(setup, choosing);
        }
      })();
      return offered({ ...setup, board }, boards);
    }
    case "rule": {
      return unavailability(change.rule, setup.players) === undefined
        ? offered({ ...setup, endRule: ruleOfKind(setup, change.rule, boards) }, boards)
        : offered(setup, boards);
    }
    case "horizon":
      switch (setup.endRule.kind) {
        case "fixedHorizon":
          return offered(
            { ...setup, endRule: { kind: "fixedHorizon", moves: change.moves } },
            boards,
          );
        case "elimination":
        case "mostChips":
        case "oneOwner":
        case "misere":
          return setup;
      }
  }
}

/** `text` as a whole number, if it is one of at most six digits. */
function parseNumber(text: string | null): number | undefined {
  return text !== null && /^[0-9]{1,6}$/.test(text) ? Number(text) : undefined;
}

/** `text` as a whole number within `allowed`, if it is one. */
function parseBounded(text: string | null, allowed: Bounds): number | undefined {
  const value = parseNumber(text);
  return value !== undefined && allowed.min <= value && value <= allowed.max ? value : undefined;
}

/**
 * `text` as a list of holes, if it is one: whole numbers, separated by commas. Whether they are
 * cells of the grid, in increasing order, is the engine's call (see `parseSetup`).
 */
function parseHoles(text: string | null): number[] | undefined {
  if (text === null || !/^(?:[0-9]{1,6}(?:,[0-9]{1,6})*)?$/.test(text)) {
    return undefined;
  }
  return text === "" ? [] : text.split(",").map(Number);
}

/** The board that `kind` and `holes` write, if they write one. */
function parseBoard(kind: string | null, holes: string | null): Board | undefined {
  switch (BOARD_KINDS.find((known) => known === kind)) {
    case "classic":
      return { kind: "classic" };
    case "hexagon":
      return { kind: "hexagon" };
    case "holes": {
      const parsed = parseHoles(holes);
      return parsed === undefined ? undefined : { kind: "holes", cells: parsed };
    }
    case undefined:
      return undefined;
  }
}

/** The kind of end rule that `text` names, if it names one. */
function parseRuleKind(text: string | null): EndRule["kind"] | undefined {
  return RULE_KINDS.find((kind) => kind === text);
}

/**
 * The setup that `text` writes (a query string, with or without a leading `?`), offered. A field
 * that is missing or invalid takes its default: the board if the engine rejects it, the rule if
 * the players do not allow it, and the moves of a fixed horizon (the suggested number) if they
 * are outside the board's bounds.
 */
export function parseSetup(
  text: string,
  defaults: Setup,
  limits: SetupLimits,
  boards: BoardOracle,
): Setup {
  const params = new URLSearchParams(text);
  const field = (name: SetupField): number =>
    parseBounded(params.get(name), limits[name]) ?? defaults[name];
  const rows = field("rows");
  const cols = field("cols");
  const players = field("players");
  const parsedBoard = parseBoard(params.get("board"), params.get("holes"));
  const board =
    parsedBoard !== undefined && boards.horizons(rows, cols, parsedBoard) !== undefined
      ? parsedBoard
      : defaults.board;
  const kind = parseRuleKind(params.get("rule")) ?? defaults.endRule.kind;
  const rule = ((): EndRule => {
    switch (kind) {
      case "fixedHorizon": {
        const horizons = boards.horizons(rows, cols, board);
        const moves =
          horizons === undefined
            ? parseNumber(params.get("moves"))
            : (parseBounded(params.get("moves"), horizons.moves) ?? horizons.suggested);
        return moves === undefined ? FALLBACK_RULE : { kind, moves };
      }
      case "elimination":
      case "mostChips":
      case "oneOwner":
      case "misere":
        return { kind };
    }
  })();
  return offered({ rows, cols, players, board, endRule: rule }, boards);
}

/** The text that `parseSetup` reads back as `setup`, if `setup` is offered. */
export function setupText(setup: Setup): string {
  const { board, endRule: rule } = setup;
  const boardFields = ((): [string, string][] => {
    switch (board.kind) {
      case "classic":
      case "hexagon":
        return [["board", board.kind]];
      case "holes":
        return [
          ["board", board.kind],
          ["holes", board.cells.map(String).join(",")],
        ];
    }
  })();
  const ruleFields = ((): [string, string][] => {
    switch (rule.kind) {
      case "fixedHorizon":
        return [
          ["rule", rule.kind],
          ["moves", String(rule.moves)],
        ];
      case "elimination":
      case "mostChips":
      case "oneOwner":
      case "misere":
        return [["rule", rule.kind]];
    }
  })();
  return new URLSearchParams([
    ...FIELDS.map((name): [string, string] => [name, String(setup[name])]),
    ...boardFields,
    ...ruleFields,
  ]).toString();
}
