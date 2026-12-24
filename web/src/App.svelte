<!--
  The page: the start screen, where the mode is chosen, or a match at this device: hot-seat, with
  every player here, against the computer, or online, as the host or a guest of a game (see
  `play`).
-->
<script lang="ts">
  import BoardView from "./lib/board/BoardView.svelte";
  import { tick } from "svelte";
  import { type Computer, faultText } from "./lib/computer.svelte";
  import type { Player, Setup, SetupLimits, Vertex } from "./lib/engine";
  import { NO_VERTICES } from "./lib/frame";
  import GameOver from "./lib/GameOver.svelte";
  import Icon from "./lib/Icon.svelte";
  import Invite from "./lib/Invite.svelte";
  import { type Match, winnerOf } from "./lib/match.svelte";
  import type { LocalSeat } from "./lib/moves.svelte";
  import OnlineStatus from "./lib/OnlineStatus.svelte";
  import { type Play, screenOf } from "./lib/play.svelte";
  import { playerTitle } from "./lib/players";
  import { endAnnouncement } from "./lib/rules-text";
  import type { BoardOracle } from "./lib/setup";
  import Scoreboard from "./lib/Scoreboard.svelte";
  import Start from "./lib/Start.svelte";
  import Toolbar from "./lib/Toolbar.svelte";
  import type { YouPlay } from "./lib/you-play";

  let {
    match,
    local,
    limits,
    boards,
    play,
    computer,
    youPlay: kept,
    keep,
  }: {
    match: Match;
    local: LocalSeat;
    computer: Computer;
    limits: SetupLimits;
    boards: BoardOracle;
    play: Play;
    /** The seat chosen against the computer on the last visit, if any: the first otherwise. */
    youPlay: YouPlay;
    /** Keeps the start screen's choices for the next visit. */
    keep: (setup: Setup, youPlay: YouPlay) => void;
  } = $props();

  const mode = $derived(play.mode);
  const screen = $derived(screenOf(mode));

  /**
   * The setup on the start screen, once it was changed there; until then, the setup of the last
   * game (at first, the one kept from the last visit).
   */
  let edited = $state.raw<Setup>();
  const chosen = $derived(edited ?? match.setup);
  /** The seat the player takes against the computer, as last chosen. */
  // svelte-ignore state_referenced_locally
  let youPlay = $state<YouPlay>(kept);

  /** The invitation to the game hosted here, if this device hosts one. */
  const invitation = $derived(
    mode.kind === "hosting" ? { link: mode.link, seats: mode.online.seats } : undefined,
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
          match.newGame();
        };
      case "computer":
        return () => {
          play.againstComputer(match.setup, youPlay);
        };
      case "start":
      case "opening":
      case "hosting":
      case "joining":
      case "guest":
      case "failed":
        return undefined;
    }
  });

  /** Whether going home leaves an online game, or the attempt to reach one. */
  const leaves = $derived(mode.kind !== "hotSeat" && mode.kind !== "computer");

  /** Whether the lobby of the game hosted here is shown: until no seat is open. */
  const lobby = $derived(mode.kind === "hosting" && !mode.online.started);

  const phase = $derived(match.phase);
  const animating = $derived(phase.kind === "animating");
  /**
   * Whether something can be stopped: an animation, or the reaction of a move that never ends,
   * which goes on behind the game-over banner.
   */
  const stoppable = $derived(animating || match.reacting);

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

  /**
   * What the board's cells are announced to hold while the reaction goes on: the board the game
   * ended on, which the engine reports, and not each wave of a reaction without end.
   */
  const spoken = $derived(
    match.reacting ? match.view.cells.map((cell) => cell.content) : undefined,
  );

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

  /** What a screen reader announces. */
  const announcement = $derived.by(() => {
    if (open > 0) {
      return `Waiting for ${String(open)} ${open === 1 ? "player" : "players"}.`;
    }
    switch (phase.kind) {
      case "awaiting":
        return [
          ...eliminated.map((p) => `${playerTitle(p)} is out.`),
          ...[...skipped].map((p) => `${playerTitle(p)} skipped.`),
          turnOf(phase.player),
        ].join(" ");
      case "animating": {
        const cell = match.view.cells[phase.report.vertex];
        const at =
          cell === undefined ? "" : ` row ${String(cell.row + 1)}, column ${String(cell.col + 1)}`;
        return `${playerTitle(phase.report.mover)} plays${at}.`;
      }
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
      keep(chosen, youPlay);
    }
  });
  // The game in progress is abandoned only when the next one starts; on the start screen, its
  // animation or reaction stops, so that nothing runs unseen.
  $effect(() => {
    if (screen === "start") {
      match.skip();
    }
  });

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

  /** Opens a game of the setup shown; once it is open, the focus moves to its invitation. */
  async function host(): Promise<void> {
    await play.host(chosen);
    if (play.mode.kind === "hosting") {
      await tick();
      invite?.focus();
    }
  }

  /**
   * Escape stops what can be stopped, unless it is meant for an open popover (the end rule, the
   * invitation), which closes on it instead: the browser closes it after this handler.
   */
  function onkeydown(event: KeyboardEvent): void {
    if (
      event.key === "Escape" &&
      stoppable &&
      !event.defaultPrevented &&
      document.querySelector(":popover-open") === null
    ) {
      match.skip();
    }
  }
</script>

<svelte:window {onkeydown} />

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
    oncomputer={againstComputer}
    onhost={() => {
      void host();
    }}
  />
{:else}
  <main>
    <h1 class="visually-hidden">Chain Reaction</h1>
    <header class="bar">
      <Scoreboard players={match.frame.players} {current} {skipped} {out} {winner} {seats} />
      <Toolbar
        {leaves}
        invitation={lobby ? undefined : invitation}
        {stoppable}
        canReplay={match.last !== undefined && !animating}
        rule={match.setup.endRule}
        onhome={home}
        onnewgame={again}
        onreplay={() => {
          match.replay();
        }}
        onskip={() => {
          match.skip();
        }}
      />
    </header>
    <OnlineStatus
      {mode}
      ondismiss={(id: number) => {
        play.online?.dismiss(id);
      }}
    />
    {#if fault !== undefined}
      <!-- An alert is announced when it is added. -->
      <p class="fault" role="alert"><Icon name="warning" />{faultText(fault)}</p>
    {/if}
    {#if lobby && invitation !== undefined}
      <section class="lobby" aria-label="Invite">
        <Invite bind:this={invite} link={invitation.link} seats={invitation.seats} />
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
      />
    {/if}
    <div class="stage">
      <BoardView
        bind:this={board}
        rows={match.view.rows}
        cols={match.view.cols}
        tiling={match.view.tiling}
        cells={match.view.cells}
        frame={match.frame}
        {spoken}
        {playable}
        current={framing}
        onpick={(vertex: Vertex) => {
          local.pick(vertex);
        }}
        onclick={stoppable
          ? () => {
              match.skip();
            }
          : undefined}
      />
    </div>
    <p class="visually-hidden" role="status" aria-live="polite">{announcement}</p>
  </main>
{/if}

<style>
  /* One screen: the bar and the banner take what they need, and the board the rest. */
  main {
    display: flex;
    flex-direction: column;
    gap: 12px;
    box-sizing: border-box;
    height: 100dvh;
    max-width: 60rem;
    margin: 0 auto;
    padding: 12px 16px 16px;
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

  /* The board sizes itself to this container (see BoardView). */
  .stage {
    flex: 1 1 0;
    min-height: 0;
    container-type: size;
  }
</style>
