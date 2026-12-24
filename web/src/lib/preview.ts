// The reaction preview (docs/design/reaction-preview.md): a move of a player here whose reaction
// goes beyond the cell played is first shown on a copy of the game, and made only when the player
// says Explode. This module decides, as a pure function of the player's actions, what is
// previewed and which move is made; `previewer.svelte.ts` shows it.
//
// Only the local seat's picks come here, so the computer's moves and remote players' moves are
// never previewed, and online nothing is sent before Explode. The engine computes the preview
// (`Game.preview`, which plays the move on a copy and changes nothing), so a move made after its
// preview does exactly what the preview showed.

import type { Content, MoveReport, PlayResult, Vertex } from "./engine";
import type { MoveRequest } from "./moves.svelte";

/**
 * Whether the move that `report` describes is previewed: whether a cell other than the one
 * played fires, as the engine reports it. A chip that only lands, or a single explosion that
 * only feeds its neighbours, is played at once.
 */
export function spreads(report: MoveReport): boolean {
  return report.waves.some((wave) => wave.fired.some((vertex) => vertex !== report.vertex));
}

/** A move shown before it is made: what it does, in answer to `request`. */
export interface Preview {
  /** The local seat's request that the move answers. */
  readonly request: MoveRequest;
  /** What the move does, as the engine computes it; its vertex is the cell picked. */
  readonly report: MoveReport;
}

/** What the player does on the board, while a move of theirs may be previewed. */
export type Action =
  /** Picks a cell: previews its move, or makes it at once. */
  | { readonly kind: "pick"; readonly vertex: Vertex }
  /** Makes the move previewed. */
  | { readonly kind: "explode" }
  /** Drops the preview, to pick another move. */
  | { readonly kind: "cancel" };

/** What an action is taken in. */
export interface Context {
  /** Whether reactions are previewed (the start screen's option). */
  readonly enabled: boolean;
  /** The move the local seat waits for, if a player here is to move. */
  readonly request: MoveRequest | undefined;
  /** What a move at a vertex would do, from the engine, without making it. */
  readonly trial: (vertex: Vertex) => PlayResult;
}

/** What an action leads to: the preview shown after it, if any, and the move made, if any. */
export interface Outcome {
  readonly preview: Preview | undefined;
  readonly move: Vertex | undefined;
}

/**
 * `preview`, if it answers `request`, the move the local seat waits for; a preview of an earlier
 * request (the game moved on, was abandoned, or the seat stopped waiting) is no longer shown.
 */
export function current(
  preview: Preview | undefined,
  request: MoveRequest | undefined,
): Preview | undefined {
  return preview?.request === request ? preview : undefined;
}

/** What picking `vertex` leads to when `shown` is the preview shown. */
function pick(shown: Preview | undefined, vertex: Vertex, context: Context): Outcome {
  const { enabled, request, trial } = context;
  if (request?.legal.includes(vertex) !== true) {
    // No player here is to move, or the cell cannot be played: nothing changes.
    return { preview: shown, move: undefined };
  }
  if (!enabled) {
    return { preview: undefined, move: vertex };
  }
  const result = trial(vertex);
  switch (result.kind) {
    case "played":
      return spreads(result.report)
        ? { preview: { request, report: result.report }, move: undefined }
        : { preview: undefined, move: vertex };
    case "rejected":
      // The engine has the last word: the seat makes the move, which the match then asks again
      // for, as for any move the engine rejects.
      return { preview: undefined, move: vertex };
  }
}

/**
 * What `action` leads to when `preview` is shown. Picking another cell drops the preview and
 * picks that cell; picking the same cell previews it again.
 */
export function act(preview: Preview | undefined, action: Action, context: Context): Outcome {
  const shown = current(preview, context.request);
  switch (action.kind) {
    case "pick":
      return pick(shown, action.vertex, context);
    case "explode":
      return { preview: undefined, move: shown?.report.vertex };
    case "cancel":
      return { preview: undefined, move: undefined };
  }
}

/**
 * What a key does while a move is previewed, as `act` takes it, or whether it is blocked: Escape
 * cancels; Enter or Space makes the move, unless a control has the focus (`own`), which takes it
 * (the Explode button, which has it at first, makes the move too). A held Enter or Space is
 * blocked: the press that picked the cell, held, would otherwise press Explode, which takes the
 * focus, before the player has seen the preview. Any other key passes.
 */
export function previewKey(
  key: { readonly key: string; readonly repeat: boolean },
  own: boolean,
): Action | "block" | "pass" {
  switch (key.key) {
    case "Escape":
      return { kind: "cancel" };
    case "Enter":
    case " ":
      return key.repeat ? "block" : own ? "pass" : { kind: "explode" };
    default:
      return "pass";
  }
}

/**
 * What the board's cells are announced to hold while `preview` is shown: its final board (where
 * a move that never ends is declared over), steady while its animation plays.
 */
export function spokenOf(preview: Preview): readonly Content[] {
  return preview.report.view.cells.map((cell) => cell.content);
}

/** The option as kept in storage. */
export function previewText(enabled: boolean): string {
  return enabled ? "on" : "off";
}

/** The option that `text` holds: on, unless it says off (it is on by default). */
export function parsePreview(text: string): boolean {
  return text !== "off";
}
