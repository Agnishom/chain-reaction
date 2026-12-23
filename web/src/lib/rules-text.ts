// What the UI says about end rules and the ends of games, in words (docs/design/end-rules.md).
// Each function lists every case, so that a new rule or end in the interface is a compile error
// here.

import type { End, EndRule } from "./engine";
import { winnerOf } from "./match.svelte";
import { playerName, playerTitle } from "./players";
import type { Unavailability } from "./setup";

/** The name of the end rule of kind `rule`. */
export function ruleName(rule: EndRule["kind"]): string {
  switch (rule) {
    case "elimination":
      return "Elimination";
    case "mostChips":
      return "Most chips";
    case "oneOwner":
      return "One owner";
    case "fixedHorizon":
      return "Fixed horizon";
    case "misere":
      return "Misère";
  }
}

/** What `rule` says, in one line. */
export function ruleSummary(rule: EndRule): string {
  switch (rule.kind) {
    case "elimination":
      return "A player left without chips is out; the last player left wins.";
    case "mostChips":
      return "When no one can add a chip, the most chips wins.";
    case "oneOwner":
      return "Once everyone has moved, the first to own every chip wins.";
    case "fixedHorizon":
      return `After ${String(rule.moves)} ${rule.moves === 1 ? "move" : "moves"}, the most chips wins.`;
    case "misere":
      return "Setting off an endless reaction loses; otherwise the most chips wins.";
  }
}

/** Why a rule is not offered, in a few words. */
export function unavailabilityText(why: Unavailability): string {
  switch (why) {
    case "needsThreePlayers":
      return "For 3 or more players";
    case "twoPlayersOnly":
      return "For 2 players only";
  }
}

/** Who won a game that ended so, as a short sentence without its full stop. */
export function resultText(end: End): string {
  const winner = winnerOf(end);
  return winner === undefined ? "Draw" : `${playerTitle(winner)} wins`;
}

/** Why a game ended so, after `moves` moves, as a short phrase. */
export function endReason(end: End, moves: number): string {
  switch (end.kind) {
    case "endless":
      return end.winner === end.mover
        ? "Endless reaction"
        : `Endless reaction set off by ${playerName(end.mover)}`;
    case "noOneCanPlace":
      return "No one can add a chip";
    case "eliminated":
      return "Last player left";
    case "oneOwner":
      return "One owner of every chip";
    case "horizon":
      return `All ${String(moves)} ${moves === 1 ? "move" : "moves"} played`;
  }
}

/** What a screen reader announces when a game ends so, after `moves` moves. */
export function endAnnouncement(end: End, moves: number): string {
  return `${endReason(end, moves)}. ${resultText(end)}.`;
}
