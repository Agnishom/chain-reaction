<!--
  The page: the start screen, where the mode is chosen, or a match at this device: hot-seat, with
  every player here, against the computer (with the analysis panel beside the board, or not), or
  online, as the host or a guest of a game (see `play`); or the review of a finished game
  (Review.svelte). A local game is saved after every move, and offered back on the start screen
  (saved-game.ts).
-->
<script lang="ts">
  import AnalysisPanel from "./lib/AnalysisPanel.svelte";
  import { type Command, type Hint, type Path, keyOf, suggested } from "./lib/analysis-tree";
  import type { Analyst } from "./lib/analyst.svelte";
  import BoardView from "./lib/board/BoardView.svelte";
  import type { DownloadTracker } from "./lib/download.svelte";
  import { tick, untrack } from "svelte";
  import { type Computer, faultText } from "./lib/computer.svelte";
  import type {
    Content,
    GameView,
    MoveReport,
    Player,
    Setup,
    SetupLimits,
    Vertex,
  } from "./lib/engine";
  import { NO_VERTICES } from "./lib/frame";
  import GameOver from "./lib/GameOver.svelte";
  import Icon from "./lib/Icon.svelte";
  import Invite from "./lib/Invite.svelte";
  import { type Match, winnerOf } from "./lib/match.svelte";
  import type { LocalSeat, MoveRequest } from "./lib/moves.svelte";
  import Notices from "./lib/Notices.svelte";
  import OnlineStatus from "./lib/OnlineStatus.svelte";
  import { type Mode, type Play, type Screen, screenOf } from "./lib/play.svelte";
  import { playerTitle } from "./lib/players";
  import type { PresenceTracker } from "./lib/presence.svelte";
  import { previewKey, spokenOf } from "./lib/preview";
  import type { Previewer } from "./lib/previewer.svelte";
  import type { Rater } from "./lib/rater.svelte";
  import Review from "./lib/Review.svelte";
  import { endAnnouncement } from "./lib/rules-text";
  import {
    type Restored,
    type SaveNotice,
    type SavedGame,
    gameOf,
    offerOf,
    saveNoticeText,
    savedOf,
  } from "./lib/saved-game";
  import type { BoardOracle } from "./lib/setup";
  import Scoreboard from "./lib/Scoreboard.svelte";
  import Start from "./lib/Start.svelte";
  import Toolbar from "./lib/Toolbar.svelte";
  import type { Motion } from "./lib/timeline";
  import { isUndoKey, undoneAnnouncement, undoneLength } from "./lib/undo";
  import type { Updater } from "./lib/update.svelte";
  import type { YouPlay } from "./lib/you-play";

  let {
    match,
    local,
    limits,
    boards,
    play,
    computer,
    analyst,
    reviewer,
    previewer,
    youPlay: kept,
    keep,
    rehearse,
    replay,
    motion,
    netDownload,
    preloadNet,
    updater,
    lastGame,
    keepGame,
    presence,
  }: {
    match: Match;
    local: LocalSeat;
    computer: Computer;
    /** The analysis mode's analyst, which keeps the tree its panel shows. */
    analyst: Analyst;
    /** The review's analyst, for its panel, and its rater, which rates every move. */
    reviewer: { readonly analyst: Analyst; readonly rater: Rater };
    limits: SetupLimits;
    boards: BoardOracle;
    play: Play;
    /** The previews of the moves of the players here, which take their picks on the board. */
    previewer: Previewer;
    /** The seat chosen against the computer on the last visit, if any: the first otherwise. */
    youPlay: YouPlay;
    /** Keeps the start screen's choices for the next visit. */
    keep: (setup: Setup, youPlay: YouPlay, previews: boolean) => void;
    /** What the last of `moves` does in the game of `setup` after the others, if they are legal. */
    rehearse: (setup: Setup, moves: readonly Vertex[]) => MoveReport | undefined;
    /** The views of the game of `setup` after each prefix of `moves`, if they are accepted. */
    replay: (setup: Setup, moves: readonly Vertex[]) => readonly GameView[] | undefined;
    /** Whether to animate with reduced motion, asked when it matters. */
    motion: () => Motion;
    /** The download of the module of online play. */
    netDownload: Pick<DownloadTracker, "current">;
    /** Starts fetching the module of online play, before it is needed. */
    preloadNet: () => void;
    /** The page's update to a newer build of the site, offered on the start screen. */
    updater: Updater;
    /** The saved game, read afresh. */
    lastGame: () => Restored;
    /**
     * Saves what the page shows: the save of the game shown, if any, its moves made by `movers`
     * (main.ts); whether storage took what was saved.
     */
    keepGame: (shown: SavedGame | undefined, movers: readonly Player[]) => boolean;
    /** Whether another tab plays the game opened here. */
    presence: PresenceTracker;
  } = $props();

  const mode = $derived(play.mode);
  const screen = $derived(screenOf(mode));

  /**
   * The setup on the start screen, once it was changed there; until then, the setup of the last
   * game (at first, the one kept from the last visit).
   */
  let edited = $state.raw<Setup>();
  const chosen = $derived(edited ?? match.setup);
  /** The seat the player takes against the computer and when hosting, as last chosen. */
  // svelte-ignore state_referenced_locally
  let youPlay = $state<YouPlay>(kept);

  /** The invitation to the game hosted here, if this device hosts one. */
  const invitation = $derived(
    mode.kind === "hosting"
      ? { link: mode.link, qr: mode.qr, seats: mode.online.seats }
      : undefined,
  );

  /** Why the computer did not move, in a game against it. */
  const fault = $derived(mode.kind === "computer" ? computer.fault : undefined);

  /**
   * A new game of the same setup, where the toolbar offers one: in hot-seat play, and against
   * the computer, with a fresh seed.
   */
  const again = $derived.by((): (() => void) | undefined => {
    switch (mode.kind) {
      case "hotSeat":
        return () => {
          play.playHere(match.setup);
        };
      case "computer": {
        const { display } = mode;
        return () => {
          play.againstComputer(match.setup, youPlay, display);
        };
      }
      case "start":
      case "opening":
      case "hosting":
      case "joining":
      case "guest":
      case "failed":
      case "review":
        return undefined;
    }
  });

  /** The game against the computer shown with the analysis panel, if this is one. */
  const analysis = $derived(
    mode.kind === "computer" && mode.display === "analysis" ? mode : undefined,
  );

  /**
   * How many moves are left when your last move is taken back, with the replies after it, in the
   * analysis mode: undefined outside it, and before your first move.
   */
  const undoTo = $derived(
    analysis === undefined ? undefined : undoneLength(match.movers, analysis.you),
  );

  /** Whether going home leaves an online game, or the attempt to reach one. */
  const leaves = $derived(mode.kind !== "hotSeat" && mode.kind !== "computer");

  /** Whether the lobby of the game hosted here is shown: until no seat is open. */
  const lobby = $derived(mode.kind === "hosting" && !mode.online.started);

  const phase = $derived(match.phase);
  const animating = $derived(phase.kind === "animating");
  /**
   * Whether something of the match can be stopped: an animation, or the reaction of a move that
   * never ends, which goes on behind the game-over banner.
   */
  const running = $derived(animating || match.reacting);

  /** The player whose turn is shown: the one to move, or the mover during an animation. */
  const current = $derived.by((): Player | undefined => {
    switch (phase.kind) {
      case "awaiting":
        return phase.player;
      case "animating":
        return phase.report.mover;
      case "over":
        return undefined;
    }
  });

  /**
   * The player whose colour frames the board: the current one or, while the reaction of a move
   * that never ends goes on behind the banner, its mover, in whose colour its vertices flash as
   * they fire.
   */
  const framing = $derived(current ?? (match.reacting ? match.last?.mover : undefined));

  const winner = $derived.by((): Player | undefined => {
    switch (phase.kind) {
      case "awaiting":
      case "animating":
        return undefined;
      case "over":
        return winnerOf(phase.end);
    }
  });

  /** The board view: what App uses of it. */
  let board = $state<{ focus: () => void }>();
  /** The invitation in the lobby: what App uses of it. */
  let invite = $state<{ focus: () => void }>();

  /** The seats still open in the online game, until it has started. */
  const open = $derived(
    play.online === undefined || play.online.started
      ? 0
      : play.online.seats.filter((seat) => seat.kind === "open").length,
  );

  /**
   * The move previewed, if any: of a player here to move, whose picks go through the previewer
   * (docs/design/reaction-preview.md).
   */
  const preview = $derived(phase.kind === "awaiting" ? previewer.preview : undefined);

  /** The board as shown: the preview's, faded, while there is one; otherwise the match's. */
  const frame = $derived(preview === undefined ? match.frame : (previewer.frame ?? match.frame));

  /** Whether the preview shown is being played, which can be skipped to its final board. */
  const previewing = $derived(preview !== undefined && previewer.animating);

  /**
   * Whether something can be stopped: the match's animation or reaction, or a preview being
   * played.
   */
  const stoppable = $derived(running || previewing);

  /**
   * Stops what can be stopped: skips the preview being played, or the match's animation. A
   * preview skipped by the toolbar's Skip button, which is then disabled and loses the focus,
   * gives it back to Explode.
   */
  function skip(): void {
    if (previewing) {
      previewer.skip();
      void tick().then(() => {
        const held = document.activeElement;
        // The browser moves the focus off a disabled control only at its next rendering.
        if (held === null || held === document.body || held.matches(":disabled")) {
          explode?.focus();
        }
      });
    } else {
      match.skip();
    }
  }

  /**
   * What the board's cells are announced to hold, if not what its frame shows: while a preview is
   * shown, its final board; while the reaction goes on, the board the game ended on, which the
   * engine reports. Not each wave, so that a focused cell is not announced again at each one.
   */
  const spoken = $derived(
    preview !== undefined
      ? spokenOf(preview)
      : match.reacting
        ? match.view.cells.map((cell) => cell.content)
        : undefined,
  );

  /**
   * Whether the analysis panel's tree is of the position on the board: while the player is to
   * move. Otherwise (the computer's turn, an animation, the end) it shows its last tree, dimmed.
   */
  const live = $derived(phase.kind === "awaiting" && local.request !== undefined);

  /**
   * The cells of the move pointed at in the analysis panel (all of a run of equal moves), lit on
   * the board in the colour of its mover.
   */
  let hinted = $state.raw<Hint>();
  /**
   * The cell pointed at on the board in the analysis mode (hovered, or focused from the keyboard),
   * whose card the panel lights, unless a move is previewed: then the preview's.
   */
  let pointed = $state<Vertex>();

  /**
   * The best moves of the position on the board, suggested on it in the analysis mode while you
   * are to move and no preview is shown (see `suggested`).
   */
  const suggestions = $derived.by(() => {
    const root = analyst.tree?.children.get(keyOf([]));
    return analysis !== undefined && live && preview === undefined && root?.kind === "ranked"
      ? suggested(root.moves)
      : [];
  });

  /**
   * The board's shape, for the analysis panel's mini boards: once per game (its setup), not per
   * move, so that a move does not lay out and draw the panel's every card again.
   */
  const shape = $derived.by(() => {
    // Read only to depend on it: the shape changes with the game, not with each move.
    // eslint-disable-next-line @typescript-eslint/no-meaningless-void-operator
    void match.setup;
    return untrack(() => ({
      rows: match.view.rows,
      cols: match.view.cols,
      tiling: match.view.tiling.kind,
      cells: match.view.cells.map(({ vertex, row, col, threshold }) => ({
        vertex,
        row,
        col,
        threshold,
      })),
    }));
  });

  /** What the board holds now. */
  function contentsNow(): readonly Content[] {
    return match.view.cells.map((cell) => cell.content);
  }

  /**
   * What the board holds at the origin of the analysis panel's tree, the root's mini board: taken
   * when the tree follows the board (after the board has drawn a move, see `played` below), so
   * that the root always shows the position the tree is of, and a click draws nothing in the panel.
   */
  let origin = $state.raw<readonly Content[]>(untrack(contentsNow));

  /** Your only opponent, if you have one: the other side of the panel's outcome bars. */
  const them = $derived.by(() => {
    const players = match.frame.players.map((view) => view.player);
    return analysis !== undefined && players.length === 2
      ? players.find((player) => player !== analysis.you)
      : undefined;
  });

  /** Makes your move at `vertex` from the analysis panel, as a click on the board, minus the preview. */
  function playFromPanel(vertex: Vertex): void {
    previewer.act({ kind: "cancel" });
    local.pick(vertex);
  }

  /** The board takes picks exactly while a player here is to move. */
  const playable = $derived(
    phase.kind === "awaiting" && local.request !== undefined
      ? new Set(local.request.legal)
      : NO_VERTICES,
  );

  /** The players skipped after the last move, shown once its animation is over. */
  const skipped = $derived(new Set(phase.kind === "animating" ? [] : (match.last?.skipped ?? [])));

  /** The players the last move put out, announced once its animation is over. */
  const eliminated = $derived(phase.kind === "animating" ? [] : (match.last?.eliminated ?? []));

  /** The players who are out; those the move shown puts out, once its animation is over. */
  const out = $derived.by(() => {
    const later = new Set(phase.kind === "animating" ? phase.report.eliminated : []);
    return new Set(match.view.out.filter((player) => !later.has(player)));
  });

  /** Who plays each seat, where the scoreboard marks them: online, and against the computer. */
  const seats = $derived(play.seats(match.frame.players.length));

  /** The turn of the player to move: the computer's, while it thinks, or someone's to play. */
  function turnOf(player: Player): string {
    return seats?.[player]?.kind === "computer"
      ? `${playerTitle(player)} (the computer) is thinking.`
      : `${playerTitle(player)} to move.`;
  }

  /** Where the cell of `vertex` is, in words. */
  function placeOf(vertex: Vertex): string {
    const cell = match.view.cells[vertex];
    return cell === undefined
      ? "a cell"
      : `row ${String(cell.row + 1)}, column ${String(cell.col + 1)}`;
  }

  /**
   * The last undo: how many moves it took back, and the history it left, announced until the
   * game moves on from it (a move, or another game).
   */
  let undone = $state.raw<{ taken: number; history: readonly Vertex[] }>();

  /** What a screen reader announces. */
  const announcement = $derived.by(() => {
    if (open > 0) {
      return `Waiting for ${String(open)} ${open === 1 ? "player" : "players"}.`;
    }
    switch (phase.kind) {
      case "awaiting":
        if (preview !== undefined) {
          return `Preview of ${placeOf(preview.report.vertex)}.`;
        }
        if (undone?.history === match.history) {
          // Not the outs and skips of the last move replayed, announced when it was made.
          return [
            undoneAnnouncement(undone.taken, match.history.length),
            turnOf(phase.player),
          ].join(" ");
        }
        return [
          ...eliminated.map((p) => `${playerTitle(p)} is out.`),
          ...[...skipped].map((p) => `${playerTitle(p)} skipped.`),
          turnOf(phase.player),
        ].join(" ");
      case "animating":
        return `${playerTitle(phase.report.mover)} plays ${placeOf(phase.report.vertex)}.`;
      case "over":
        return endAnnouncement(phase.end, match.view.moves);
    }
  });

  // The URL carries no setup: it is the page, and a guest's also joins its game again. The start
  // screen's choices are kept for the next visit instead.
  $effect(() => {
    const address = `${window.location.pathname}${screen === "start" ? "" : play.fragment}`;
    window.history.replaceState(window.history.state, "", address);
  });
  $effect(() => {
    if (screen === "start") {
      keep(chosen, youPlay, previewer.enabled);
    }
  });
  // The local game shown is saved after every move (an undo included, back to no move, and a review
  // from its end), and the game this page saved last is marked left once the page shows another
  // (the start screen, or the game of New game or Again, saved once a player here moves in it, not
  // at the computer's first move). Storage that refuses is reported once.
  /** Whether storage refused a save, already reported. */
  let refused = false;
  /** Whether storage refused a save (until dismissed). */
  let unsaved = $state(false);
  $effect(() => {
    const shown = savedOf(mode, match.setup, match.history);
    const movers = match.movers;
    untrack(() => {
      if (!keepGame(shown, movers) && !refused) {
        refused = true;
        unsaved = true;
      }
    });
  });
  // The other tabs ask this one whether it plays the game they open.
  $effect(() => {
    const current = gameOf(mode);
    untrack(() => {
      presence.send({ kind: "shown", game: current });
    });
  });

  /**
   * The saved game, as the start screen offers it: read afresh each time the screen shows, before
   * it is drawn, so that the start screen shows with its offer (and gives it the focus).
   */
  let restored = $state.raw<Restored>(untrack(() => lastGame()));
  const offer = $derived(offerOf(restored));
  $effect.pre(() => {
    if (screen === "start") {
      restored = untrack(() => lastGame());
    }
  });
  /** Whether the start screen tells that the saved game could not be restored (until dismissed). */
  let unrestorable = $state(true);

  /** The problems with saving games shown on the screen `where`, each dismissed on its own. */
  function noticesOn(
    where: Screen,
  ): readonly { key: SaveNotice; text: string; dismiss: () => void }[] {
    const all: readonly { key: SaveNotice; on: boolean; dismiss: () => void }[] = [
      {
        key: "unrestorable",
        on: where === "start" && unrestorable && restored.kind === "broken",
        dismiss: () => {
          unrestorable = false;
        },
      },
      {
        key: "unsaved",
        on: unsaved,
        dismiss: () => {
          unsaved = false;
        },
      },
      {
        key: "elsewhere",
        on: where === "game" && presence.elsewhere,
        dismiss: () => {
          presence.send({ kind: "dismissed" });
        },
      },
    ];
    return all
      .filter((notice) => notice.on)
      .map(({ key, dismiss }) => ({ key, text: saveNoticeText(key), dismiss }));
  }

  /**
   * Opens the saved game, read afresh: an unfinished one where it was, as it was shown (with the
   * analysis panel, or not), and a finished one in its review. The other tabs are asked whether
   * they play it. If there is none any more, the start screen offers what there is.
   */
  function resume(): void {
    restored = lastGame();
    if (restored.kind !== "saved") {
      return;
    }
    const { game: saved, over } = restored;
    previewer.act({ kind: "cancel" });
    edited = undefined;
    if (!play.reopen(saved.mode, saved.setup, saved.moves)) {
      return;
    }
    // The moves the game opens with are not moves for the analysis panel to follow.
    followed = match.last;
    unfollowed = [];
    if (over) {
      analyse();
    } else {
      presence.send({ kind: "opened", game: saved.mode.game });
      void focusBoard();
    }
  }

  // The game in progress is abandoned only when the next one starts; on the start screen, its
  // animation or reaction stops, so that nothing runs unseen.
  $effect(() => {
    if (screen === "start") {
      match.skip();
      untrack(() => {
        previewer.act({ kind: "cancel" });
      });
    }
  });

  // The analysis follows the game: afresh for each position the player is to move in, from the
  // start of each game, frozen once the player has moved (so that it asks nothing more while the
  // computer thinks), and stopped (its worker with it) outside the analysis mode.
  /** The mode and the request the analysis was last shown for. */
  let analysed: { mode: Mode | undefined; request: MoveRequest | undefined } = {
    mode: undefined,
    request: undefined,
  };
  $effect(() => {
    const request = local.request;
    const shown = analysis;
    untrack(() => {
      if (shown !== analysed.mode) {
        analyst.stop();
        unfollowed = [];
        hinted = undefined;
        analysed = { mode: shown, request: undefined };
      }
      if (shown !== undefined && request !== undefined && request !== analysed.request) {
        analysed = { mode: shown, request };
        // The position shown supersedes the moves still to follow.
        unfollowed = [];
        origin = contentsNow();
        analyst.show({ setup: request.setup, history: request.history, viewer: shown.you });
      } else if (request === undefined && analysed.request !== undefined) {
        analysed = { mode: shown, request: undefined };
        analyst.freeze();
      }
    });
  });

  // Each move made on the board re-roots the analysis panel's tree at the node it leads to, so that
  // the panel follows the game without starting again: once the board has drawn the move, so that
  // the panel's work never delays the board's answer to a click. A game the page opened with (the
  // saved one, straight back in) is shown as it is, its moves not followed.
  let followed: MoveReport | undefined = untrack(() => match.last);
  /** Runs `then` once the browser has drawn the next frame (a hidden page draws none: on return). */
  function afterPaint(then: () => void): void {
    requestAnimationFrame(() => {
      setTimeout(then, 0);
    });
  }
  /** The moves made on the board that the panel is still to follow, if it is to. */
  let unfollowed: Vertex[] = [];
  $effect(() => {
    const last = match.last;
    const shown = analysis;
    untrack(() => {
      if (last !== followed) {
        followed = last;
        if (shown !== undefined && last !== undefined) {
          hinted = undefined;
          unfollowed.push(last.vertex);
          if (unfollowed.length === 1) {
            afterPaint(() => {
              const moves = unfollowed;
              unfollowed = [];
              origin = contentsNow();
              analyst.played(moves);
            });
          }
        }
      }
    });
  });

  /** The Explode button of the preview shown, if any. */
  let explode = $state<HTMLButtonElement>();
  // A preview moves the focus to its Explode button; once it is gone (made or cancelled), the
  // focus it held goes back to the board.
  let previewed = false;
  $effect(() => {
    if (preview !== undefined) {
      void tick().then(() => explode?.focus());
    } else if (previewed) {
      void focusBoard({ ifLost: true });
    }
    previewed = preview !== undefined;
  });

  /** Whether a key pressed on `target` is its own: a control's, which takes Enter and Space. */
  function ownKeys(target: EventTarget | null): boolean {
    return (
      target instanceof Element && target.closest("button, input, select, a, summary") !== null
    );
  }

  // When the game hosted here starts, the lobby goes, and the focus it held moves to the board.
  let lobbied = false;
  $effect(() => {
    if (lobbied && !lobby && mode.kind === "hosting") {
      void focusBoard({ ifLost: true });
    }
    lobbied = lobby;
  });

  function home(): void {
    edited = undefined;
    play.home();
  }

  function playHere(): void {
    play.playHere(chosen);
    void focusBoard();
  }

  function againstComputer(): void {
    play.againstComputer(chosen, youPlay);
    void focusBoard();
  }

  function analyseAgainstComputer(): void {
    play.againstComputer(chosen, youPlay, "analysis");
    void focusBoard();
  }

  /**
   * A new game: of the same setup in hot-seat play and against the computer; otherwise, chosen
   * on the start screen.
   */
  function newGame(): void {
    (again ?? home)();
  }

  /**
   * Moves the focus to the board once what held it (the game-over banner, the start screen or
   * the lobby) is gone; with `ifLost`, only if nothing else has it.
   */
  async function focusBoard({ ifLost = false } = {}): Promise<void> {
    await tick();
    if (!ifLost || document.activeElement === null || document.activeElement === document.body) {
      board?.focus();
    }
  }

  /**
   * Takes your last move back, with the computer's replies after it, in the analysis mode
   * (docs/design/analysis-mode.md, the Undo bullet): a preview is cancelled and an animation
   * skipped, then the game is rebuilt from the moves left (`play.rewind`, which cancels the
   * computer's search; a finished game reopens). The panel follows with the next request, which
   * shows the position with the tree it had, if the analyst still has it. The live region says
   * how many moves went back (`undone`). An Undo button that this disables gives the focus to the
   * board.
   */
  function undo(): void {
    const left = undoTo;
    if (left === undefined) {
      return;
    }
    previewer.act({ kind: "cancel" });
    match.skip();
    hinted = undefined;
    const taken = match.history.length - left;
    play.rewind(match.setup, match.history.slice(0, left));
    undone = { taken, history: match.history };
    // The moves the rebuilt game replays are not moves for the panel to follow.
    followed = match.last;
    unfollowed = [];
    void tick().then(() => {
      const held = document.activeElement;
      // The browser moves the focus off a disabled control only at its next rendering.
      if (held === null || held === document.body || held.matches(":disabled")) {
        board?.focus();
      }
    });
  }

  /**
   * Opens the finished game in a review (docs/design/analysis-mode.md, "Analysing a finished
   * game"): a preview is cancelled and the reaction behind the banner stopped, then the mode
   * becomes the review, which leaves an online game (nothing more is sent). The player here, if
   * one seat was this device's, takes the chart's side.
   */
  function analyse(): void {
    if (phase.kind !== "over") {
      return;
    }
    previewer.act({ kind: "cancel" });
    match.skip();
    const here =
      mode.kind === "computer"
        ? mode.you
        : (play.online?.seats.findIndex((seat) => seat.kind === "here") ?? -1);
    play.review(
      { setup: match.setup, moves: match.history, movers: match.movers, end: phase.end },
      here >= 0 ? here : undefined,
    );
  }

  /**
   * A new game from a review: of the same setup and mode, in hot-seat play and against the
   * computer (with a fresh seed); none for an online game, which goes home instead.
   */
  const reviewAgain = $derived.by((): (() => void) | undefined => {
    if (mode.kind !== "review" || mode.back === undefined) {
      return undefined;
    }
    const { game, back } = mode;
    return () => {
      switch (back.kind) {
        case "hotSeat":
          play.playHere(game.setup);
          break;
        case "computer":
          play.againstComputer(game.setup, youPlay, back.display);
          break;
      }
      void focusBoard();
    };
  });

  /** Whether a key pressed on `target` is for a text field, which has its own undo. */
  function editing(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLElement &&
      (target.isContentEditable || target.closest("input, textarea") !== null)
    );
  }

  /** Opens a game of the setup shown; once it is open, the focus moves to its invitation. */
  async function host(): Promise<void> {
    await play.host(chosen, youPlay);
    if (play.mode.kind === "hosting") {
      await tick();
      invite?.focus();
    }
  }

  /**
   * Keys of the game, unless meant for an open popover (the end rule, the invitation), which
   * closes on Escape instead (the browser closes it after this handler). While a move is
   * previewed, the keys are `previewKey`'s: Escape cancels it, Enter or Space makes it, unless a
   * control has the focus, and a held Enter or Space is blocked. Otherwise Escape stops what can
   * be stopped. In the analysis mode, Ctrl+Z (Cmd+Z on a Mac) takes your last move back, once per
   * press (a held key's repeats are blocked).
   */
  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || document.querySelector(":popover-open") !== null) {
      return;
    }
    if (analysis !== undefined && isUndoKey(event) && !editing(event.target)) {
      event.preventDefault();
      if (!event.repeat) {
        undo();
      }
    } else if (preview !== undefined) {
      const pressed = previewKey(event, ownKeys(event.target));
      if (pressed !== "pass") {
        // Blocked too: a held key's repeats do not press the button that has the focus.
        event.preventDefault();
        if (pressed !== "block") {
          previewer.act(pressed);
        }
      }
    } else if (event.key === "Escape" && running) {
      match.skip();
    }
  }
</script>

<!-- Another tab may have saved a game: the start screen offers it. -->
<svelte:window
  {onkeydown}
  onstorage={() => {
    if (screen === "start") {
      restored = lastGame();
    }
  }}
/>

<!-- Over the board, by the cell previewed: make the move, or not. -->
{#snippet previewControls()}
  <div class="decide">
    <button
      bind:this={explode}
      type="button"
      class="round explode"
      title="Explode"
      aria-label="Explode"
      aria-keyshortcuts="Enter"
      onclick={() => {
        previewer.act({ kind: "explode" });
      }}
    >
      <Icon name="explode" />
    </button>
    <button
      type="button"
      class="round"
      title="Cancel"
      aria-label="Cancel"
      aria-keyshortcuts="Escape"
      onclick={() => {
        previewer.act({ kind: "cancel" });
      }}
    >
      <Icon name="dismiss" />
    </button>
  </div>
{/snippet}

{#if screen === "start"}
  <Start
    setup={chosen}
    {limits}
    {boards}
    {mode}
    onsetup={(setup: Setup) => {
      edited = setup;
    }}
    onplayhere={playHere}
    {youPlay}
    onyouplay={(choice: YouPlay) => {
      youPlay = choice;
    }}
    previews={previewer.enabled}
    onpreviews={(on: boolean) => {
      previewer.enabled = on;
    }}
    oncomputer={againstComputer}
    onanalysis={analyseAgainstComputer}
    onhost={() => {
      void host();
    }}
    download={netDownload.current}
    onnearhost={preloadNet}
    update={updater.current}
    onupdate={() => {
      updater.send({ kind: "apply" });
    }}
    {offer}
    onresume={resume}
    notices={noticesOn("start")}
  />
{:else if mode.kind === "review"}
  {#key mode}
    <Review
      review={mode}
      analyst={reviewer.analyst}
      rater={reviewer.rater}
      {replay}
      {rehearse}
      {motion}
      onhome={home}
      onnewgame={reviewAgain}
      onback={mode.back === undefined
        ? undefined
        : () => {
            play.leaveReview();
          }}
    />
  {/key}
{:else}
  <main class={{ analysing: analysis !== undefined }}>
    <h1 class="visually-hidden">Chain Reaction</h1>
    <div class="play">
      <header class="bar">
        <Scoreboard players={match.frame.players} {current} {skipped} {out} {winner} {seats} />
        <Toolbar
          {leaves}
          invitation={lobby ? undefined : invitation}
          {stoppable}
          canReplay={match.last !== undefined && !animating}
          canUndo={undoTo !== undefined}
          rule={match.setup.endRule}
          onhome={home}
          onnewgame={again}
          onundo={analysis === undefined ? undefined : undo}
          onreplay={() => {
            previewer.act({ kind: "cancel" });
            match.replay();
          }}
          onskip={skip}
        />
      </header>
      <OnlineStatus
        {mode}
        download={netDownload.current}
        ondismiss={(id: number) => {
          play.online?.dismiss(id);
        }}
        onfocuslost={() => {
          void focusBoard({ ifLost: true });
        }}
      />
      <Notices
        notices={noticesOn("game")}
        onfocuslost={() => {
          void focusBoard({ ifLost: true });
        }}
      />
      {#if fault !== undefined}
        <!-- An alert is announced when it is added. -->
        <p class="fault" role="alert"><Icon name="warning" />{faultText(fault)}</p>
      {/if}
      {#if lobby && invitation !== undefined}
        <section class="lobby" aria-label="Invite">
          <Invite
            bind:this={invite}
            link={invitation.link}
            qr={invitation.qr}
            seats={invitation.seats}
          />
        </section>
      {/if}
      {#if phase.kind === "over"}
        <GameOver
          end={phase.end}
          moves={match.view.moves}
          onnewgame={() => {
            newGame();
            void focusBoard();
          }}
          onreplay={() => {
            match.replay();
            void focusBoard();
          }}
          onanalyse={analyse}
        />
      {/if}
      <div class="stage">
        <BoardView
          bind:this={board}
          rows={match.view.rows}
          cols={match.view.cols}
          tiling={match.view.tiling}
          cells={match.view.cells}
          {frame}
          {spoken}
          {playable}
          current={framing}
          faded={preview !== undefined}
          floating={preview === undefined
            ? undefined
            : { anchor: preview.report.vertex, controls: previewControls }}
          onpick={(vertex: Vertex) => {
            previewer.act({ kind: "pick", vertex });
          }}
          onclick={running
            ? () => {
                match.skip();
              }
            : undefined}
          hinted={live ? hinted : undefined}
          coordinates={analysis !== undefined}
          {suggestions}
          onpoint={analysis === undefined
            ? undefined
            : (vertex: Vertex | undefined) => {
                pointed = vertex;
              }}
        />
      </div>
    </div>
    {#if analysis !== undefined}
      <AnalysisPanel
        tree={analyst.tree}
        base={analyst.history}
        progress={analyst.progress}
        failure={analyst.failure}
        {live}
        you={analysis.you}
        {them}
        rule={match.setup.endRule}
        {shape}
        now={origin}
        lit={live ? (preview?.report.vertex ?? pointed) : undefined}
        canPlay={live}
        motion={motion()}
        onact={(command: Command) => {
          analyst.act(command);
        }}
        onhint={(hint: Hint | undefined) => {
          hinted = hint;
        }}
        onplay={playFromPanel}
        rehearse={(path: Path) => rehearse(match.setup, [...analyst.history, ...path])}
      />
    {/if}
    <p class="visually-hidden" role="status" aria-live="polite">{announcement}</p>
  </main>
{/if}

<style>
  /* One screen: the bar and the banner take what they need, and the board the rest. */
  main {
    box-sizing: border-box;
    height: 100dvh;
    max-width: 60rem;
    margin: 0 auto;
    /* Clear of the notch, the status bar and the home indicator in the installed app
       (viewport-fit=cover) [ref:safe-areas]; where there are none, the insets are 0. */
    padding: max(12px, env(safe-area-inset-top)) max(16px, env(safe-area-inset-right))
      max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }

  .play {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 0;
  }

  /* With the analysis panel: below the board on a narrow screen, at most under half of it. */
  .analysing {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .analysing .play {
    flex: 1 1 0;
    height: auto;
  }

  .analysing :global(.analysis) {
    flex: 0 1 auto;
    max-height: 45dvh;
  }

  /* Open, it takes all of that, so that the tree has room to be panned in. */
  .analysing :global(.analysis.open) {
    flex-basis: 45dvh;
  }

  /* On a wide screen, a column beside the board, about a third of the width: the game stays the
     larger part. */
  @media (min-width: 48rem) {
    .analysing {
      display: grid;
      grid-template-columns: minmax(0, 2fr) minmax(16rem, 1fr);
      gap: 16px;
      max-width: 96rem;
    }

    .analysing .play {
      height: 100%;
    }

    .analysing :global(.analysis) {
      max-height: none;
    }
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .fault {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
  }

  .lobby {
    padding: 12px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--pill-bg);
  }

  .decide {
    display: flex;
    gap: 8px;
  }

  /* Round, raised over the board's cells. */
  .round {
    display: inline-grid;
    place-items: center;
    width: var(--tap); /* [ref:tap-size] */
    height: var(--tap);
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 50%;
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 2px 8px var(--shadow);
    cursor: pointer;
    touch-action: manipulation;
  }

  .round:hover {
    border-color: var(--fg);
  }

  .round:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  /* In the mover's colour, as the board's frame. */
  .explode {
    border-color: var(--accent, var(--fg));
    background: var(--accent, var(--fg));
    color: var(--bg);
  }

  .explode:hover {
    border-color: var(--fg);
  }

  /* The board sizes itself to this container (see BoardView). */
  .stage {
    flex: 1 1 0;
    min-height: 0;
    container-type: size;
  }
</style>
