// What the UI says about online play: the connection, and every problem, in words. Each function
// lists every case, so that a new case in the interface is a compile error here.

import type { MoveError } from "./engine";
import type {
  Divergence,
  GuestProblem,
  Loss,
  ProposeError,
  RecordError,
  Rejection,
  SeatsError,
  SessionEnd,
  StateProblem,
  Violation,
} from "./net";
import type { Connection, Problem } from "./online.svelte";
import type { JoinFailure, OpenFailure } from "./play.svelte";
import { playerName } from "./players";

/** The number of a move, from 1, after the first `ply` moves. */
function moveNumber(ply: number): string {
  return String(ply + 1);
}

/** Why a session ended. */
export function endText(end: SessionEnd): string {
  switch (end.kind) {
    case "full":
      return "The game is full";
    case "versionMismatch":
      return `The host runs another version of the game (${String(end.theirs)}; this page runs ${String(end.ours)})`;
    case "unnamedVersion":
      return `The host runs another version of the game (this page runs ${String(end.ours)})`;
    case "left":
      return "You left the game";
    case "hostLeft":
      return "The host ended the game";
    case "replaced":
      return "The game goes on in another tab";
    case "refused":
      return "The link leads to no game: the host turned the connection down";
    case "endpointClosed":
      return "This page can no longer connect";
  }
}

/** Why the connection to the host was lost. */
function lossText(loss: Loss): string {
  switch (loss.kind) {
    case "unreachable":
      return "the host cannot be reached";
    case "timedOut":
      return "the host did not answer in time";
    case "dropped":
      return "the connection was lost";
    case "breach":
      return "the host broke the protocol";
    case "expelled":
      return "the host closed the connection";
  }
}

/** The state of the link to the game. */
export function connectionText(connection: Connection): string {
  switch (connection.kind) {
    case "hosting":
      return "Hosting";
    case "closed":
      return "The game has ended";
    case "connecting":
      return "Connecting to the host…";
    case "connected":
      return "Connected";
    case "reconnecting":
      return `Reconnecting (attempt ${String(connection.attempt)}): ${lossText(connection.cause)}…`;
    case "ended":
      return endText(connection.end);
  }
}

/** Why a move is not allowed. */
function moveErrorText(error: MoveError): string {
  switch (error.kind) {
    case "gameOver":
      return "the game is over";
    case "notAVertex":
      return "there is no such cell";
    case "occupiedByOther":
      return `the cell holds ${playerName(error.owner)} chips`;
  }
}

/** Why the host did not play a move. */
function rejectionText(reason: Rejection): string {
  switch (reason.kind) {
    case "notStarted":
      return "the game has not started";
    case "notYourTurn":
      return "it is not this player's turn";
    case "stale":
      return "the game had moved on";
    case "illegal":
      return moveErrorText(reason.error);
  }
}

/** Why a guest's own checks refused a move. */
function proposeText(error: ProposeError): string {
  switch (error.kind) {
    case "waiting":
      return "the game has not arrived yet";
    case "notStarted":
      return "the game has not started";
    case "notYourTurn":
      return "it is not your turn";
    case "illegal":
      return moveErrorText(error.error);
  }
}

/** How a record contradicts the game so far. */
function divergenceText(divergence: Divergence): string {
  switch (divergence.kind) {
    case "otherSetup":
      return "it has another board or players";
    case "shorter":
      return "it has fewer moves";
    case "rewritten":
      return `it changes move ${moveNumber(divergence.index)}`;
    case "illegal":
      return `move ${moveNumber(divergence.index)} is not allowed: ${moveErrorText(divergence.error)}`;
  }
}

/** Why the seats the host sent do not fit the game. */
function seatsText(error: SeatsError): string {
  switch (error.kind) {
    case "count":
      return `there are ${String(error.seats)} seats for ${String(error.players)} players`;
    case "noneYours":
      return "none of them is yours";
    case "severalYours":
      return "more than one of them is yours";
    case "openWithMoves":
      return "a seat is open although moves were made";
    case "reopened":
      return "a seat is open again";
    case "moved":
      return `your seat moved from ${playerName(error.was)} to ${playerName(error.now)}`;
  }
}

/** Why the host's first record is not a game. */
function recordText(error: RecordError): string {
  switch (error.kind) {
    case "setup":
      return "The host sent a board that is not allowed";
    case "illegal":
      return `The host sent a game whose move ${moveNumber(error.index)} is not allowed: ${moveErrorText(error.error)}`;
  }
}

/** Why a state from the host was rejected. */
function stateText(problem: StateProblem): string {
  switch (problem.kind) {
    case "record":
      return recordText(problem.error);
    case "divergence":
      return `The host sent a game that contradicts the moves so far: ${divergenceText(problem.divergence)}`;
    case "seats":
      return `The host sent seats that do not fit the game: ${seatsText(problem.error)}`;
  }
}

/** A breach of the protocol, by `who`. */
function violationText(who: string, violation: Violation): string {
  switch (violation.kind) {
    case "versionMismatch":
      return `${who} runs another version of the game (${String(violation.theirs)}; this page runs ${String(violation.ours)})`;
    case "tooLarge":
      return `${who} sent a message too large to read`;
    case "truncated":
      return `${who} sent a message cut short`;
    case "malformed":
      return `${who} sent a message that could not be read`;
    case "silent":
      return `${who} connected but said nothing`;
    case "backlog":
      return `${who} stopped reading, and was disconnected`;
  }
}

/** What was wrong with what the host sent. */
function hostProblemText(problem: GuestProblem): string {
  switch (problem.kind) {
    case "state":
      return stateText(problem.problem);
    case "violation":
      return violationText("The host", problem.violation);
  }
}

/** A problem, in a sentence. */
export function problemText(problem: Problem): string {
  switch (problem.kind) {
    case "rejected":
      return `Move ${moveNumber(problem.ply)} not played: ${rejectionText(problem.reason)}`;
    case "refused":
      return `Move not sent: ${proposeText(problem.error)}`;
    case "notSent":
      return "Move not sent: there is no connection to the host";
    case "host":
      return hostProblemText(problem.problem);
    case "peer":
      return violationText(`A guest (${problem.peer})`, problem.violation);
    case "divergence":
      return `The board here disagrees with the game at move ${moveNumber(problem.ply)}, so the game cannot go on here`;
    case "fault":
      return `Online play failed: ${problem.message}`;
  }
}

/**
 * The module of online play could not be loaded. Trying again helps once the page is back online.
 * After the site was deployed again, a reload fetches the new page, unless a service worker serves
 * the old one: then the update button, which the start screen shows while the new build waits,
 * does (network.ts).
 */
const NOT_LOADED = "Online play could not be loaded: check the connection, or reload the page";

/** Why a game could not be opened. */
export function openErrorText(error: OpenFailure): string {
  switch (error.kind) {
    case "setup":
      return "This board cannot be played online";
    case "seatCount":
      return "Every player needs a seat";
    case "unavailable":
      return `Networking is unavailable: ${error.detail}`;
    case "offline":
      return "No relay could be reached, so guests could not join";
    case "notLoaded":
      return NOT_LOADED;
    case "fault":
      return `The game could not be opened: ${error.message}`;
  }
}

/** Why a game could not be joined. */
export function joinErrorText(error: JoinFailure): string {
  switch (error.kind) {
    case "badTicket":
      return "This link is not a link to a game";
    case "unavailable":
      return `Networking is unavailable: ${error.detail}`;
    case "notLoaded":
      return NOT_LOADED;
    case "fault":
      return `The game could not be joined: ${error.message}`;
  }
}
