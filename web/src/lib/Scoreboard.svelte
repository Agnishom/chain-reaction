<!--
  One pill per player: their glyph and chips, the player to move raised, the winner crowned, a
  player who is out faded and struck through. In
  an online game, each pill also says where the player is, and whether a remote player is
  connected; against the computer, which players it plays.
-->
<script lang="ts">
  import type { Player, PlayerView } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import type { ShownSeat } from "./play.svelte";
  import { playerColour, playerName } from "./players";

  let {
    players,
    current,
    skipped,
    out,
    winner,
    seats,
  }: {
    /** Every player in turn order, with their chips on the board shown. */
    players: readonly PlayerView[];
    current: Player | undefined;
    skipped: ReadonlySet<Player>;
    /** The players who are out (under Elimination). */
    out: ReadonlySet<Player>;
    winner: Player | undefined;
    /** Online or against the computer, who plays each seat, one per player in turn order. */
    seats: readonly ShownSeat[] | undefined;
  } = $props();

  /** How a seat is marked: an icon and its name. */
  interface Mark {
    readonly icon: IconName;
    readonly name: string;
    readonly title: string;
  }

  function mark(seat: ShownSeat): Mark {
    switch (seat.kind) {
      case "here":
        return { icon: "here", name: "at this device", title: "At this device" };
      case "remote":
        return seat.connected
          ? { icon: "remote", name: "online", title: "Online" }
          : { icon: "disconnected", name: "disconnected", title: "Disconnected" };
      case "open":
        return { icon: "open", name: "open seat", title: "Open seat" };
      case "computer":
        return { icon: "computer", name: "the computer", title: "Computer" };
    }
  }

  const marks = $derived(seats?.map(mark));

  /** Whether `player` is remote and disconnected. */
  function away(player: Player): boolean {
    const seat = seats?.[player];
    return seat?.kind === "remote" && !seat.connected;
  }

  function label(player: Player, chips: number): string {
    const notes = [
      marks?.[player]?.name,
      out.has(player) ? "out" : undefined,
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
      class={[
        "pill",
        {
          current: player === current,
          winner: player === winner,
          away: away(player),
          out: out.has(player),
        },
      ]}
      style:--colour={playerColour(player)}
      aria-current={player === current ? "true" : undefined}
      aria-label={label(player, chips)}
      title={playerName(player)}
    >
      <Glyph {player} />
      <span class="chips">{chips}</span>
      {@render seatNote(marks?.[player])}
      {#if out.has(player)}
        <span class="note" title="Out"><Icon name="out" /></span>
      {/if}
      {#if skipped.has(player)}
        <span class="note" title="Skipped"><Icon name="skipped" /></span>
      {/if}
      {#if player === winner}
        <span class="note crown" title="Winner"><Icon name="crown" /></span>
      {/if}
    </li>
  {/each}
</ul>

{#snippet seatNote(seatMark: Mark | undefined)}
  {#if seatMark !== undefined}
    <span class="note" title={seatMark.title}><Icon name={seatMark.icon} /></span>
  {/if}
{/snippet}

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

  /* A remote player who is not connected: faded, behind a dashed outline. */
  .pill.away {
    border-style: dashed;
    border-color: var(--muted);
    opacity: 0.7;
  }

  /* A player who is out: faded, the chips struck through. */
  .pill.out {
    opacity: 0.55;
  }

  .pill.out .chips {
    text-decoration: line-through;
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
