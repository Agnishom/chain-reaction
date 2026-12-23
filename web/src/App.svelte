<!--
  The page: the start screen, where the mode is chosen, or a match at this device: hot-seat, with
  every player here, or online, as the host or a guest of a game (see `play`).
-->
<script lang="ts">
  import BoardView from "./lib/board/BoardView.svelte";
  import { tick } from "svelte";
  import type { Player, Setup, SetupLimits, Vertex } from "./lib/engine";
  import { NO_VERTICES } from "./lib/frame";
  import GameOver from "./lib/GameOver.svelte";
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

  let {
    match,
    local,
    limits,
    boards,
    play,
    keep,
  }: {
    match: Match;
    local: LocalSeat;
    limits: SetupLimits;
    boards: BoardOracle;
    play: Play;
    /** Keeps the start screen's choices for the next visit. */
    keep: (setup: Setup) => void;
  } = $props();

  const mode = $derived(play.mode);
  const screen = $derived(screenOf(mode));

  /**
   * The setup on the start screen, once it was changed there; until then, the setup of the last
   * game (at first, the one kept from the last visit).
   */
  let edited = $state.raw<Setup>();
  const chosen = $derived(edited ?? match.setup);

  /** The invitation to the game hosted here, if this device hosts one. */
  const invitation = $derived(
    mode.kind === "hosting" ? { link: mode.link, seats: mode.online.seats } : undefined,
  );

  /** Whether the lobby of the game hosted here is shown: until no seat is open. */
  const lobby = $derived(mode.kind === "hosting" && !mode.online.started);

  const phase = $derived(match.phase);
  const animating = $derived(phase.kind === "animating");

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
          `${playerTitle(phase.player)} to move.`,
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
      keep(chosen);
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

  /** A new game: of the same setup in hot-seat play; otherwise, chosen on the start screen. */
  function newGame(): void {
    switch (mode.kind) {
      case "hotSeat":
        match.newGame();
        break;
      case "start":
      case "opening":
      case "hosting":
      case "joining":
      case "guest":
      case "failed":
        home();
        break;
    }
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

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Escape" && animating) {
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
    onhost={() => {
      void host();
    }}
  />
{:else}
  <main>
    <h1 class="visually-hidden">Chain Reaction</h1>
    <header class="bar">
      <Scoreboard
        players={match.frame.players}
        {current}
        {skipped}
        {out}
        {winner}
        seats={play.online?.seats}
      />
      <Toolbar
        leaves={mode.kind !== "hotSeat"}
        invitation={lobby ? undefined : invitation}
        {animating}
        canReplay={match.last !== undefined && !animating}
        rule={match.setup.endRule}
        onhome={home}
        onnewgame={mode.kind === "hotSeat"
          ? () => {
              match.newGame();
            }
          : undefined}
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
        {playable}
        {current}
        onpick={(vertex: Vertex) => {
          local.pick(vertex);
        }}
        onclick={animating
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
