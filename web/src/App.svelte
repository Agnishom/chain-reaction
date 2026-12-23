<!-- Hot-seat play: every seat is a player at this computer. -->
<script lang="ts">
  import BoardView from "./lib/board/BoardView.svelte";
  import { tick } from "svelte";
  import type { Player, Setup, SetupLimits, Vertex } from "./lib/engine";
  import { NO_VERTICES } from "./lib/frame";
  import GameOver from "./lib/GameOver.svelte";
  import { type Match, winnerOf } from "./lib/match.svelte";
  import type { LocalSeat } from "./lib/moves.svelte";
  import { playerTitle } from "./lib/players";
  import Scoreboard from "./lib/Scoreboard.svelte";
  import { setupQuery } from "./lib/setup";
  import Toolbar from "./lib/Toolbar.svelte";

  let { match, local, limits }: { match: Match; local: LocalSeat; limits: SetupLimits } = $props();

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

  /** The board takes picks exactly while a player here is to move. */
  const playable = $derived(
    phase.kind === "awaiting" && local.request !== undefined
      ? new Set(local.request.legal)
      : NO_VERTICES,
  );

  /** The players skipped after the last move, shown once its animation is over. */
  const skipped = $derived(new Set(phase.kind === "animating" ? [] : (match.last?.skipped ?? [])));

  /** What a screen reader announces. */
  const announcement = $derived.by(() => {
    switch (phase.kind) {
      case "awaiting":
        return [
          ...[...skipped].map((p) => `${playerTitle(p)} skipped.`),
          `${playerTitle(phase.player)} to move.`,
        ].join(" ");
      case "animating": {
        const cell = match.view.cells[phase.report.vertex];
        const at =
          cell === undefined ? "" : ` row ${String(cell.row + 1)}, column ${String(cell.col + 1)}`;
        return `${playerTitle(phase.report.mover)} plays${at}.`;
      }
      case "over": {
        const { end } = phase;
        switch (end.kind) {
          case "endless":
            return `Endless reaction. ${playerTitle(end.winner)} wins.`;
          case "noOneCanPlace":
            return winner === undefined ? "Draw." : `${playerTitle(winner)} wins.`;
        }
      }
    }
  });

  // The URL reproduces the game in progress, from the page's first game on.
  $effect(() => {
    window.history.replaceState(window.history.state, "", setupQuery(match.setup));
  });

  function newGame(setup?: Setup): void {
    // A rejected setup leaves the game in progress, which the URL already describes.
    match.newGame(setup);
  }

  /** Moves the focus to the board once the game-over banner, which held it, is gone. */
  async function focusBoard(): Promise<void> {
    await tick();
    board?.focus();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Escape" && animating) {
      match.skip();
    }
  }
</script>

<svelte:window {onkeydown} />

<main>
  <h1 class="visually-hidden">Chain Reaction</h1>
  <header class="bar">
    <Scoreboard players={match.frame.players} {current} {skipped} {winner} />
    <Toolbar
      setup={match.setup}
      {limits}
      {animating}
      canReplay={match.last !== undefined && !animating}
      onnewgame={newGame}
      onreplay={() => {
        match.replay();
      }}
      onskip={() => {
        match.skip();
      }}
    />
  </header>
  {#if phase.kind === "over"}
    <GameOver
      end={phase.end}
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

  /* The board sizes itself to this container (see BoardView). */
  .stage {
    flex: 1 1 0;
    min-height: 0;
    container-type: size;
  }
</style>
