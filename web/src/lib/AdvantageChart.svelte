<!--
  The chart of the advantage over a finished game, in its review (docs/design/analysis-mode.md,
  "Analysing a finished game"): one column per position, the end included, each a bar from the
  middle in the colour of the player it leans towards (see `chartOf`). With two players it is a
  tug of war, the chart's player up and the other down, their glyphs at the left edge; with more,
  each bar is the advantage of the player to move. A position not yet rated is a faint tick, filled
  in as the rater goes. The position selected is highlighted; clicking a column selects it.

  It is the review's slider: focusable, with the position as its value and the move played and its
  rating as its value's text, stepped by ← and →, Home and End (`reviewKey`).
-->
<script lang="ts">
  import Glyph from "./Glyph.svelte";
  import type { Player } from "./engine";
  import { playerColour, playerName } from "./players";
  import { type Column, type Step, columnAt, reviewKey } from "./review";

  let {
    columns,
    selected,
    duel,
    valuetext,
    onselect,
    onstep,
  }: {
    columns: readonly Column[];
    /** The position selected, an index of `columns`. */
    selected: number;
    /** With two players: the player up, and the player down. */
    duel: { readonly up: Player; readonly down: Player } | undefined;
    /** What the position selected is, in words. */
    valuetext: string;
    onselect: (index: number) => void;
    onstep: (step: Step) => void;
  } = $props();

  /** How to read the chart, as its tooltip. */
  const legend = $derived(
    duel === undefined
      ? "The advantage of the player to move: up when ahead, down when behind"
      : `The advantage: up for ${playerName(duel.up)}, down for ${playerName(duel.down)}`,
  );

  /** The width of a column in the drawing's units; the drawing is 100 high. */
  const WIDTH = 10;

  /** A column's bar, from the middle to its lean, as a rectangle in the drawing's units. */
  function barOf(column: Column): { y: number; height: number } {
    if (column.lean === undefined) {
      return { y: 48, height: 4 };
    }
    const top = Math.min(50, 100 * (1 - column.lean));
    const bottom = Math.max(50, 100 * (1 - column.lean));
    // An even position still shows a sliver, so that it is not taken for one not rated.
    return bottom - top < 2 ? { y: 49, height: 2 } : { y: top, height: bottom - top };
  }

  function onclick(event: MouseEvent): void {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    if (box.width > 0) {
      onselect(columnAt((event.clientX - box.left) / box.width, columns.length));
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    const step = reviewKey(event);
    if (step !== undefined) {
      event.preventDefault();
      onstep(step);
    }
  }
</script>

<div class="chart">
  {#if duel !== undefined}
    <span class="sides" aria-hidden="true">
      <Glyph player={duel.up} />
      <Glyph player={duel.down} />
    </span>
  {/if}
  <div
    class="plot"
    role="slider"
    tabindex="0"
    aria-label="Advantage over the game"
    aria-valuemin={1}
    aria-valuemax={columns.length}
    aria-valuenow={selected + 1}
    aria-valuetext={valuetext}
    aria-keyshortcuts="ArrowLeft ArrowRight Home End"
    title={legend}
    {onclick}
    {onkeydown}
  >
    <svg
      viewBox="0 0 {String(columns.length * WIDTH)} 100"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      {#if duel !== undefined}
        <rect
          class="half"
          x="0"
          y="0"
          width={columns.length * WIDTH}
          height="50"
          style:fill={playerColour(duel.up)}
        />
        <rect
          class="half"
          x="0"
          y="50"
          width={columns.length * WIDTH}
          height="50"
          style:fill={playerColour(duel.down)}
        />
      {/if}
      <rect class="selected" x={selected * WIDTH} y="0" width={WIDTH} height="100" />
      <line class="middle" x1="0" y1="50" x2={columns.length * WIDTH} y2="50" />
      {#each columns as column, index (index)}
        {const bar = $derived(barOf(column))}
        <rect
          class={["bar", { unrated: column.lean === undefined }]}
          x={index * WIDTH + 1.5}
          y={bar.y}
          width={WIDTH - 3}
          height={bar.height}
          style:fill={column.player === undefined ? undefined : playerColour(column.player)}
        />
      {/each}
    </svg>
  </div>
</div>

<style>
  .chart {
    display: flex;
    align-items: stretch;
    gap: 4px;
  }

  /* The glyphs of the two sides: the chart's player up, the other down. */
  .sides {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 2px 0;
    font-size: 0.75rem;
  }

  /* Lower on a narrow screen, where the review's board needs the height. */
  .plot {
    flex: 1 1 auto;
    min-width: 0;
    height: 40px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    overflow: hidden;
    cursor: pointer;
    touch-action: manipulation;
  }

  @media (min-width: 48rem) {
    .plot {
      height: 52px;
    }
  }

  .plot:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .half {
    opacity: 0.07;
  }

  .middle {
    stroke: var(--cell-border);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }

  .selected {
    fill: var(--fg);
    opacity: 0.14;
  }

  .bar {
    fill: var(--muted);
  }

  .bar.unrated {
    opacity: 0.35;
  }
</style>
