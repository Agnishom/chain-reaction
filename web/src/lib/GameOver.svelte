<!--
  The result of a game that is over, and why it ended, beside the board, which stays fully
  visible; a new game, the last move replayed, or the game analysed (its review).
-->
<script lang="ts">
  import type { End } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { winnerOf } from "./match.svelte";
  import { playerColour } from "./players";
  import { endReason, resultText } from "./rules-text";

  let {
    end,
    moves,
    onnewgame,
    onreplay,
    onanalyse,
  }: {
    end: End;
    /** The number of moves made. */
    moves: number;
    onnewgame: () => void;
    onreplay: () => void;
    /** Opens the finished game in a review (docs/design/analysis-mode.md). */
    onanalyse: () => void;
  } = $props();

  let newGame = $state<HTMLButtonElement>();

  $effect(() => {
    newGame?.focus();
  });

  const winner = $derived(winnerOf(end));

  const endless = $derived.by(() => {
    switch (end.kind) {
      case "endless":
        return true;
      case "noOneCanPlace":
      case "eliminated":
      case "oneOwner":
      case "horizon":
        return false;
    }
  });
</script>

<div class="banner" role="group" aria-label="Game over">
  <div class="summary">
    <p class="result">
      {#if winner !== undefined}
        <Glyph player={winner} />
        <span style:color={playerColour(winner)}>{resultText(end)}</span>
      {:else}
        <span>{resultText(end)}</span>
      {/if}
    </p>
    <p class="reason">
      {#if endless}<Icon name="endless" />{/if}
      {endReason(end, moves)}
    </p>
  </div>
  <div class="actions">
    <button bind:this={newGame} type="button" class="action primary" onclick={onnewgame}>
      <Icon name="newGame" />
      New game
    </button>
    <button
      type="button"
      class="action"
      title="Replay last move"
      aria-label="Replay last move"
      onclick={onreplay}
    >
      <Icon name="replay" />
    </button>
    <button
      type="button"
      class="action"
      title="Analyse the game"
      aria-label="Analyse the game"
      onclick={onanalyse}
    >
      <Icon name="analyse" />
    </button>
  </div>
</div>

<style>
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 8px 16px;
    padding: 10px 16px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: color-mix(in srgb, var(--bg) 92%, transparent);
    box-shadow: 0 8px 24px var(--shadow);
    backdrop-filter: blur(4px);
  }

  .summary {
    display: grid;
    gap: 2px;
  }

  .reason {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: var(--muted);
  }

  .result {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 1.25rem;
    font-weight: 700;
  }

  .result :global(.glyph) {
    width: 1.4em;
    height: 1.4em;
  }

  .actions {
    display: flex;
    gap: 6px;
  }

  .action {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: var(--tap); /* [ref:tap-size] */
    min-width: var(--tap);
    justify-content: center;
    padding: 0 12px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }

  .action.primary {
    border-color: var(--fg);
    background: var(--fg);
    color: var(--bg);
    font-weight: 600;
  }

  .action:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }
</style>
