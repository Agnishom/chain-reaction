<!--
  A board in miniature, not interactive: the analysis panel's picture of the board a move leads
  to. It draws the cells as the board does, at a small size: laid out on the same grid tracks
  (`gridArea`), each cell tinted by its owner, and its chips drawn by CellFace; the cell of the move
  is ringed, and the board is framed in the mover's colour. Decorative: the panel names the move.
-->
<script lang="ts">
  import type { CellView, Content, Player, Vertex } from "../engine";
  import { type TilingKind, gridArea, outline } from "../layout";
  import { playerColour } from "../players";
  import CellFace from "./CellFace.svelte";

  /** Where a cell is, and its threshold. */
  type Place = Pick<CellView, "vertex" | "row" | "col" | "threshold">;

  let {
    rows,
    cols,
    tiling,
    cells,
    contents,
    placed,
    mover,
    width,
  }: {
    rows: number;
    cols: number;
    tiling: TilingKind;
    /** The cells, in the order of the vertices. */
    cells: readonly Place[];
    /** What every vertex holds, in the order of the vertices. */
    contents: readonly Content[];
    /** The cell of the move that led to this board, if any, ringed. */
    placed: Vertex | undefined;
    /** The player who made that move, whose colour frames the board, if any. */
    mover: Player | undefined;
    /** How wide the picture is, as a CSS length. */
    width: string;
  } = $props();

  const hex = $derived(tiling === "hexagonal");

  /** A hexagon's outline in its own box, and the box: as on the board. */
  const HEXAGON = outline({ row: 0, col: 0 }, "hexagonal", 0.92);
  const HEX_BOX = `0 0 1 ${(2 / Math.sqrt(3)).toFixed(4)}`;

  /** The cells as drawn: where each sits, and what it holds. */
  const shown = $derived(
    cells.flatMap((place) => {
      const content = contents[place.vertex];
      if (content === undefined) {
        return [];
      }
      const owner = content.kind === "owned" ? content.owner : undefined;
      const full = content.kind === "owned" && content.chips === place.threshold - 1;
      return [{ place, content, owner, full, area: gridArea(place, tiling) }];
    }),
  );
</script>

<div
  class={["thumbnail", hex ? "hex" : "square"]}
  style:width
  style:--rows={rows}
  style:--cols={cols}
  style:--accent={mover === undefined ? undefined : playerColour(mover)}
  aria-hidden="true"
>
  {#each shown as cell (cell.place.vertex)}
    <div
      class={["cell", { owned: cell.owner !== undefined, full: cell.full }]}
      style:grid-row={cell.area.row}
      style:grid-column={cell.area.col}
      style:--owner={cell.owner === undefined ? undefined : playerColour(cell.owner)}
    >
      {#if hex}
        <svg class="tile" viewBox={HEX_BOX}>
          <path class="shape" d={HEXAGON} />
        </svg>
      {/if}
      <CellFace threshold={cell.place.threshold} content={cell.content} ghost={undefined} />
      {#if placed === cell.place.vertex}
        <span class="placed"></span>
      {/if}
    </div>
  {/each}
</div>

<style>
  .thumbnail {
    --gap: 1px;
    display: grid;
    gap: var(--gap);
    box-sizing: border-box;
    padding: var(--gap);
    border: 2px solid var(--accent, var(--cell-border));
    border-radius: 4px;
    background: var(--board-bg);
  }

  .square {
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-template-rows: repeat(var(--rows), 1fr);
  }

  .hex {
    grid-template-columns: repeat(calc(2 * var(--cols) + 1), minmax(0, 1fr));
    grid-template-rows: repeat(calc(3 * var(--rows) + 1), 1fr);
    gap: 0;
  }

  .cell {
    position: relative;
    aspect-ratio: 1;
    min-width: 0;
  }

  .square .cell {
    box-sizing: border-box;
    border: 1px solid var(--cell-border);
    border-radius: 2px;
    background: var(--cell-bg);
  }

  .square .cell.owned {
    background: color-mix(in srgb, var(--owner) var(--tint), var(--cell-bg));
  }

  .square .cell.full {
    border-color: var(--owner);
  }

  .hex .cell {
    aspect-ratio: 0.866;
  }

  .tile {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .shape {
    fill: var(--cell-bg);
    stroke: var(--cell-border);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }

  .owned .shape {
    fill: color-mix(in srgb, var(--owner) var(--tint), var(--cell-bg));
  }

  .full .shape {
    stroke: var(--owner);
  }

  /* Small, the empty slots would only blur the chips: they are left out. */
  .thumbnail :global(.slot) {
    display: none;
  }

  /* The cell of the move: ringed in the colour of the text, as the board marks the last move. */
  .placed {
    position: absolute;
    inset: -1px;
    border-radius: 2px;
    box-shadow: inset 0 0 0 1.5px var(--fg);
    pointer-events: none;
  }

  .hex .placed {
    inset: 14% 10%;
    border-radius: 50%;
  }
</style>
