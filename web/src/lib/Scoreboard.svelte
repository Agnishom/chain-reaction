<!-- One pill per player: their glyph and chips, the player to move raised, the winner crowned. -->
<script lang="ts">
  import type { Player, PlayerView } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { playerColour, playerName } from "./players";

  let {
    players,
    current,
    skipped,
    winner,
  }: {
    /** Every player in turn order, with their chips on the board shown. */
    players: readonly PlayerView[];
    current: Player | undefined;
    skipped: ReadonlySet<Player>;
    winner: Player | undefined;
  } = $props();

  function label(player: Player, chips: number): string {
    const notes = [
      player === current ? "to move" : undefined,
      skipped.has(player) ? "skipped" : undefined,
      player === winner ? "winner" : undefined,
    ].filter((note) => note !== undefined);
    return [`${playerName(player)}: ${String(chips)} chips`, ...notes].join(", ");
  }
</script>

<ul class="scoreboard">
  {#each players as { player, chips } (player)}
    <li
      class={["pill", { current: player === current, winner: player === winner }]}
      style:--colour={playerColour(player)}
      aria-current={player === current ? "true" : undefined}
      aria-label={label(player, chips)}
      title={playerName(player)}
    >
      <Glyph {player} />
      <span class="chips">{chips}</span>
      {#if skipped.has(player)}
        <span class="note" title="Skipped"><Icon name="skipped" /></span>
      {/if}
      {#if player === winner}
        <span class="note crown" title="Winner"><Icon name="crown" /></span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .scoreboard {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 2px 10px;
    border: 2px solid transparent;
    border-radius: 999px;
    background: var(--pill-bg);
    font-variant-numeric: tabular-nums;
    transition:
      transform 150ms,
      border-color 150ms;
  }

  .pill.current {
    border-color: var(--colour);
    background: color-mix(in srgb, var(--colour) var(--tint), var(--pill-bg));
    transform: translateY(-2px);
    box-shadow: 0 2px 6px var(--shadow);
  }

  .pill.winner {
    border-color: var(--colour);
  }

  .chips {
    min-width: 1.5ch;
    font-weight: 600;
  }

  .note {
    display: inline-flex;
    color: var(--muted);
  }

  .crown {
    color: var(--colour);
  }

  @media (prefers-reduced-motion: reduce) {
    .pill {
      transition: none;
    }

    .pill.current {
      transform: none;
    }
  }
</style>
