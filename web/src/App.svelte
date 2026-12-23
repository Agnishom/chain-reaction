<script lang="ts">
  import { Grid } from "./lib/wasm/chain_reaction_wasm.js";

  // Placeholder slice: shows each cell's critical mass, as computed by the engine.
  const grid = new Grid(9, 6);
  const cells = Array.from({ length: grid.rows }, (_, row) =>
    Array.from({ length: grid.cols }, (_, col) => ({
      key: `${String(row)},${String(col)}`,
      criticalMass: grid.criticalMass(row, col),
    })),
  ).flat();
</script>

<main>
  <h1>Chain Reaction</h1>
  <div class="board" style:--cols={grid.cols}>
    {#each cells as cell (cell.key)}
      <div class="cell">{cell.criticalMass ?? ""}</div>
    {/each}
  </div>
</main>

<style>
  .board {
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 3rem));
    gap: 2px;
  }

  .cell {
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    background: var(--cell-bg);
    border: 1px solid var(--cell-border);
    border-radius: 4px;
  }
</style>
