<!-- The result of a game that is over, beside the board, which stays fully visible. -->
<script lang="ts">
  import type { End } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { winnerOf } from "./match.svelte";
  import { playerColour, playerTitle } from "./players";

  let { end, onnewgame, onreplay }: { end: End; onnewgame: () => void; onreplay: () => void } =
    $props();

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
        return false;
    }
  });
</script>

<div class="banner" role="group" aria-label="Game over">
  <p class="result">
    {#if endless}
      <span class="endless" title="Endless reaction"><Icon name="endless" /></span>
    {/if}
    {#if winner !== undefined}
      <Glyph player={winner} />
      <span style:color={playerColour(winner)}>{playerTitle(winner)} wins</span>
    {:else}
      <span>Draw</span>
    {/if}
  </p>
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

  .endless {
    display: inline-flex;
    color: var(--muted);
  }

  .actions {
    display: flex;
    gap: 6px;
  }

  .action {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 40px;
    min-width: 40px;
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
