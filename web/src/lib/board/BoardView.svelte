<!--
  A board: shows a frame and reports picks of playable cells. It knows neither the engine nor
  turns, so that every mode of play, and the explainers, can show a board with it.

  Keyboard: the WAI-ARIA grid pattern, with a roving tab stop; Enter or Space picks the cell.
-->
<script lang="ts">
  import type { CellView, Content, Player, Vertex } from "../engine";
  import type { Frame } from "../frame";
  import { type Position, clamp, navigate, navigationOf } from "../navigation";
  import { playerColour, playerName } from "../players";
  import CellFace from "./CellFace.svelte";

  /** Where a cell is, and its threshold. */
  type Place = Pick<CellView, "vertex" | "row" | "col" | "threshold">;

  let {
    rows,
    cols,
    cells,
    frame,
    playable,
    current,
    onpick,
    onclick,
  }: {
    rows: number;
    cols: number;
    /** The cells, in the order of the vertices. */
    cells: readonly Place[];
    frame: Frame;
    /** The vertices that can be picked. */
    playable: ReadonlySet<Vertex>;
    /** The player whose colour frames the board, and whose ghost chip playable cells show. */
    current: Player | undefined;
    /** Called when a playable cell is picked. */
    onpick: (vertex: Vertex) => void;
    /** Called on any click on the board, if given (for instance, to skip an animation). */
    onclick?: (() => void) | undefined;
  } = $props();

  let grid = $state<HTMLElement>();
  /** The cell with the tab stop, as last set; kept within the board by `focused`. */
  let cursor = $state<Position>({ row: 0, col: 0 });
  const focused = $derived(clamp(cursor, { rows, cols }));

  /** Focuses the cell at `position`. */
  function focusCell(position: Position): void {
    grid
      ?.querySelector<HTMLElement>(
        `[data-row="${String(position.row)}"][data-col="${String(position.col)}"]`,
      )
      ?.focus();
  }

  /** Moves the keyboard focus to the board: to its cell with the tab stop. */
  export function focus(): void {
    focusCell(focused);
  }

  /** A cell as shown: where it is, and what it holds in the frame. */
  interface Shown {
    readonly place: Place;
    readonly content: Content;
    readonly owner: Player | undefined;
    /** Whether it holds one chip below its threshold, so that the next chip makes it fire. */
    readonly full: boolean;
    readonly playable: boolean;
    readonly label: string;
  }

  function shown(place: Place, content: Content): Shown {
    const at = `Row ${String(place.row + 1)}, column ${String(place.col + 1)}`;
    const common = { place, content, playable: playable.has(place.vertex) };
    switch (content.kind) {
      case "empty":
        return {
          ...common,
          owner: undefined,
          full: false,
          label: `${at}: empty, 0 of ${String(place.threshold)}`,
        };
      case "owned":
        return {
          ...common,
          owner: content.owner,
          full: content.chips === place.threshold - 1,
          label: `${at}: ${String(content.chips)} of ${String(place.threshold)}, ${playerName(content.owner)}`,
        };
    }
  }

  /** The cells, row by row. */
  const lines = $derived.by(() => {
    const all = cells.flatMap((place): Shown[] => {
      const content = frame.contents[place.vertex];
      return content === undefined ? [] : [shown(place, content)];
    });
    return Array.from({ length: rows }, (_, row) => all.filter(({ place }) => place.row === row));
  });

  function onkeydown(event: KeyboardEvent): void {
    const navigation = navigationOf(event);
    if (navigation === undefined) {
      return;
    }
    event.preventDefault();
    cursor = navigate(focused, navigation, { rows, cols });
    focusCell(cursor);
  }
</script>

<div
  bind:this={grid}
  class={["board", { skippable: onclick !== undefined }]}
  role="grid"
  tabindex="-1"
  aria-label="Board"
  style:--rows={rows}
  style:--cols={cols}
  style:--accent={current === undefined ? undefined : playerColour(current)}
  {onkeydown}
  onclick={() => onclick?.()}
>
  {#each lines as line, row (row)}
    <div class="row" role="row">
      {#each line as cell (cell.place.vertex)}
        <div class="gridcell" role="gridcell">
          <button
            type="button"
            class={[
              "cell",
              { playable: cell.playable, owned: cell.owner !== undefined, full: cell.full },
            ]}
            style:--owner={cell.owner === undefined ? undefined : playerColour(cell.owner)}
            data-row={cell.place.row}
            data-col={cell.place.col}
            tabindex={cell.place.row === focused.row && cell.place.col === focused.col ? 0 : -1}
            aria-label={cell.label}
            aria-disabled={!cell.playable}
            onfocus={() => (cursor = { row: cell.place.row, col: cell.place.col })}
            onclick={() => {
              if (cell.playable) {
                onpick(cell.place.vertex);
              }
            }}
          >
            <CellFace
              threshold={cell.place.threshold}
              content={cell.content}
              ghost={cell.playable ? current : undefined}
            />
            {#if frame.placed === cell.place.vertex}
              <span class="mark placed"></span>
            {/if}
            <!-- Keyed by the frame, so that a mark shown in two frames in a row plays again. -->
            {#key frame}
              {#if frame.fired.has(cell.place.vertex)}
                <span class="mark fired"></span>
              {/if}
              {#if frame.captured.has(cell.place.vertex)}
                <span class="mark captured"></span>
              {/if}
            {/key}
          </button>
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .board {
    --gap: 3px;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    gap: var(--gap);
    box-sizing: border-box;
    /* Square cells: as wide as the container allows, and as high (or, outside a size
       container, as the window): the cells take the height left after the gaps, the padding
       and the border, ((rows + 1) gaps and 6px), in the ratio of columns to rows. */
    width: min(
      100%,
      calc(
        (100cqh - (var(--rows) + 1) * var(--gap) - 6px) * var(--cols) / var(--rows) +
          (var(--cols) + 1) * var(--gap) + 6px
      ),
      calc(var(--cols) * 5rem)
    );
    margin-inline: auto;
    padding: var(--gap);
    border: 3px solid var(--accent, var(--cell-border));
    border-radius: 10px;
    background: var(--board-bg);
    touch-action: manipulation;
    transition: border-color 200ms;
  }

  .board:focus {
    outline: none;
  }

  .row {
    display: contents;
  }

  .gridcell {
    aspect-ratio: 1;
    min-width: 0;
  }

  .cell {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 6px;
    background: var(--cell-bg);
    color: inherit;
    font: inherit;
    cursor: not-allowed;
    -webkit-tap-highlight-color: transparent;
  }

  .skippable .cell {
    cursor: pointer;
  }

  .cell.owned {
    background: color-mix(in srgb, var(--owner) var(--tint), var(--cell-bg));
  }

  /* One chip below the threshold: the next chip makes it fire. */
  .cell.full {
    border: 3px solid var(--owner);
  }

  .cell.playable {
    cursor: pointer;
  }

  .cell.playable:hover {
    border-color: var(--accent, var(--cell-border));
  }

  .cell.full.playable:hover {
    border-color: var(--owner);
  }

  .cell.playable:hover :global(.ghost),
  .cell.playable:focus-visible :global(.ghost) {
    opacity: 0.4;
  }

  .cell:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
    z-index: 1;
  }

  .mark {
    position: absolute;
    inset: -1px;
    border-radius: 6px;
    pointer-events: none;
  }

  .placed {
    inset: 3px;
    border: 2px dotted var(--placed-ring);
    border-radius: 4px;
  }

  .fired {
    animation: fire 320ms ease-out both;
  }

  .captured {
    animation: capture 360ms steps(2, jump-none) both;
  }

  @keyframes fire {
    from {
      background: color-mix(in srgb, var(--accent) 60%, transparent);
      box-shadow: 0 0 0 0 var(--accent);
    }
    to {
      background: transparent;
      box-shadow: 0 0 0 6px transparent;
    }
  }

  @keyframes capture {
    from {
      outline: 3px solid var(--owner, var(--accent));
      outline-offset: -3px;
    }
    to {
      outline: 3px solid transparent;
      outline-offset: -3px;
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .cell.full :global(.face) {
      animation: jitter 1.6s ease-in-out infinite;
    }
  }

  @keyframes jitter {
    0%,
    100% {
      transform: translate(0, 0);
    }
    25% {
      transform: translate(1.5%, -1%);
    }
    75% {
      transform: translate(-1.5%, 1%);
    }
  }

  /* Reduced motion: static outlines instead of flashes. */
  @media (prefers-reduced-motion: reduce) {
    .fired {
      animation: none;
      outline: 2px dashed var(--accent);
      outline-offset: -5px;
    }

    .captured {
      animation: none;
      outline: 3px solid var(--owner, var(--accent));
      outline-offset: -3px;
    }

    .board,
    .cell :global(.ghost) {
      transition: none;
    }
  }
</style>
