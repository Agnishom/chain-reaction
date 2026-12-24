<!--
  A board in miniature (the analysis panel's): the paths of `miniBoard` (mini-board.ts) painted in
  the theme's colours, one element per kind of mark rather than per cell, so that many of them are
  cheap. Framed in the colour of the player who moved, if any. Decorative: the panel names the move.
-->
<script lang="ts">
  import type { Player } from "../engine";
  import type { MiniGeometry } from "../mini-board";
  import { playerColour } from "../players";

  let { geometry, mover }: { geometry: MiniGeometry; mover: Player | undefined } = $props();

  /** The room around the cells, in cells. */
  const PAD = 0.12;
  const box = $derived(
    `${String(-PAD)} ${String(-PAD)} ${String(geometry.width + 2 * PAD)} ${String(geometry.height + 2 * PAD)}`,
  );
</script>

<svg
  class="mini"
  viewBox={box}
  aria-hidden="true"
  style:--accent={mover === undefined ? undefined : playerColour(mover)}
>
  <rect
    class="ground"
    x={-PAD}
    y={-PAD}
    width={geometry.width + 2 * PAD}
    height={geometry.height + 2 * PAD}
    rx="0.25"
  />
  <path class="cells" d={geometry.cells} />
  {#each geometry.owned as owned (owned.player)}
    <path class="owned" d={owned.d} style:--owner={playerColour(owned.player)} />
  {/each}
  {#each geometry.full as full (full.player)}
    <path class="full" d={full.d} style:--owner={playerColour(full.player)} />
  {/each}
  {#if geometry.fired !== ""}
    <path class="fired" d={geometry.fired} />
  {/if}
  {#each geometry.chips as chips (chips.player)}
    <path class="chips" d={chips.d} style:fill={playerColour(chips.player)} />
  {/each}
  {#if geometry.placed !== ""}
    <path class="placed" d={geometry.placed} />
  {/if}
</svg>

<style>
  .mini {
    display: block;
    width: 100%;
    height: 100%;
  }

  .ground {
    fill: var(--board-bg);
    stroke: var(--accent, var(--cell-border));
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }

  .cells {
    fill: var(--cell-bg);
    stroke: var(--cell-border);
    stroke-width: 0.5px;
    vector-effect: non-scaling-stroke;
  }

  .owned {
    fill: color-mix(in srgb, var(--owner) calc(var(--tint) * 1.6), var(--cell-bg));
  }

  .full {
    fill: none;
    stroke: var(--owner);
    stroke-width: 1.25px;
    vector-effect: non-scaling-stroke;
  }

  .fired {
    fill: color-mix(in srgb, var(--accent, var(--fg)) 55%, transparent);
  }

  .chips {
    stroke: var(--chip-edge);
    stroke-width: 0.5px;
    vector-effect: non-scaling-stroke;
  }

  .placed {
    fill: none;
    stroke: var(--fg);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
</style>
