<!--
  A board: shows a frame and reports picks of playable cells. It knows neither the engine nor
  turns, so that every mode of play, and the explainers, can show a board with it.

  Cells are laid out on a CSS grid, each placed at its row and column, so that holes are gaps.
  Squares take one track each way. Hexagons (odd rows shifted right by half a cell, see
  layout.ts) take two column tracks of half a cell and four row tracks of a quarter, so that a
  row overlaps the next by a quarter: a hexagon's button is clipped to its shape, which it draws
  in SVG, with its marks.

  Keyboard: the WAI-ARIA grid pattern, with a roving tab stop (see navigation.ts); Enter or
  Space picks the cell.

  A board may show a frame faded (a move previewed, not made), whose names then say so (see
  cell-label.ts), and float controls over itself, anchored to a cell and kept inside its edges
  (see `floatOver`): outside the grid, which holds only rows. For the analysis mode it may show
  its coordinates along its top and left edges, the names the analysis uses (`columnName`, `rowName`); suggest
  moves, as ghost chips with a rank badge, which never take a click from the cell; light the cells
  pointed at from outside it (a card of the analysis panel), in the colour of the player whose
  move it is; and report the cell pointed at on it (`onpoint`), hovered or focused from the
  keyboard: the gaps between cells keep the last one, and only leaving the board points at none. A
  finger does not hover: what it touches is not pointed at, and its taps are reported apart
  (`ontap`). For the review of a
  finished game it marks the move played from the position shown (`played`): a dashed ring in its
  mover's colour, with the mover's ghost chip, and its cell's name says so.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { CellView, Content, Player, Tiling, Vertex } from "../engine";
  import type { Frame } from "../frame";
  import { columnName, rowName } from "../analysis-text";
  import { cellLabel } from "../cell-label";
  import { type Box, type Point, floatOver, gridArea, outline } from "../layout";
  import { type Position, layoutOf, navigate, navigationOf, settle } from "../navigation";
  import { playerColour } from "../players";
  import CellFace from "./CellFace.svelte";

  /** Where a cell is, and its threshold. */
  type Place = Pick<CellView, "vertex" | "row" | "col" | "threshold">;

  let {
    rows,
    cols,
    tiling,
    cells,
    frame,
    spoken,
    playable,
    current,
    onpick,
    onclick,
    faded = false,
    floating,
    hinted,
    coordinates = false,
    suggestions = [],
    onpoint,
    ontap,
    played,
  }: {
    rows: number;
    cols: number;
    tiling: Tiling;
    /** The cells, in the order of the vertices. */
    cells: readonly Place[];
    frame: Frame;
    /**
     * What the cells' accessible names say each holds, in the order of the vertices, if not what
     * `frame` shows: so that a frame that keeps changing does not have a focused cell announced
     * again at each change.
     */
    spoken?: readonly Content[] | undefined;
    /** The vertices that can be picked. */
    playable: ReadonlySet<Vertex>;
    /** The player whose colour frames the board, and whose ghost chip playable cells show. */
    current: Player | undefined;
    /** Called when a playable cell is picked. */
    onpick: (vertex: Vertex) => void;
    /** Called on any click on the board, if given (for instance, to skip an animation). */
    onclick?: (() => void) | undefined;
    /**
     * Whether the frame is a move previewed, not made: shown faded, and said to be a preview in
     * the names of the board and its cells.
     */
    faded?: boolean;
    /** Controls floating over the board, anchored to the cell of a vertex, if any. */
    floating?: { readonly anchor: Vertex; readonly controls: Snippet } | undefined;
    /**
     * The cells pointed at from outside the board, if any: the cell of a move hovered or focused
     * in the analysis panel (or the cells of a run of equal moves), lit in the colour of the
     * player who makes it, `mover`; with its ghost chip if that is the player to move.
     */
    hinted?: { readonly vertices: readonly Vertex[]; readonly mover: Player } | undefined;
    /** Whether to show the coordinates along the edges. */
    coordinates?: boolean;
    /**
     * The moves suggested, each with its rank (from 1), shown as ghost chips with a badge; one
     * without a rank (one of a long run of equally good moves) only has a small dot.
     */
    suggestions?: readonly { readonly vertex: Vertex; readonly rank: number | undefined }[];
    /**
     * Called with the cell pointed at (hovered by a mouse or a pen, or focused from the keyboard),
     * or with none when it is left.
     */
    onpoint?: ((vertex: Vertex | undefined) => void) | undefined;
    /** Called with the cell tapped by a finger, playable or not, if given. */
    ontap?: ((vertex: Vertex) => void) | undefined;
    /** The move played from the position shown, in a review: its cell and who made it. */
    played?: { readonly vertex: Vertex; readonly mover: Player } | undefined;
  } = $props();

  /** The rank of each suggested vertex. */
  const ranks = $derived(new Map(suggestions.map(({ vertex, rank }) => [vertex, rank])));
  /** The cells pointed at from outside, and whether their ghost chips are shown. */
  const hints = $derived(new Set(hinted?.vertices ?? []));
  const ownHint = $derived(hinted !== undefined && hinted.mover === current);

  /** The vertex of the cell of an event's target, if any. */
  function vertexAt(target: EventTarget | null): Vertex | undefined {
    const button = target instanceof Element ? target.closest<HTMLElement>("[data-vertex]") : null;
    return button === null ? undefined : Number(button.dataset.vertex);
  }

  const hex = $derived(tiling.kind === "hexagonal");
  const layout = $derived(layoutOf(tiling.kind, cells));

  let grid = $state<HTMLElement>();
  /** The cell with the tab stop, as last set; kept on a cell of the board by `focused`. */
  let cursor = $state<Position>({ row: 0, col: 0 });
  const focused = $derived(settle(cursor, layout));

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
    if (focused !== undefined) {
      focusCell(focused);
    }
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
    /** Where it sits on the grid's tracks. */
    readonly area: { readonly row: string; readonly col: string };
  }

  /** The cell at `place`, holding `content`, whose name says it holds `said`. */
  function shown(place: Place, content: Content, said: Content): Shown {
    const common = {
      place,
      content,
      playable: playable.has(place.vertex),
      area: gridArea(place, tiling.kind),
      label: `${cellLabel(place, said, faded)}${played?.vertex === place.vertex ? ", the move played" : ""}`,
    };
    switch (content.kind) {
      case "empty":
        return { ...common, owner: undefined, full: false };
      case "owned":
        return {
          ...common,
          owner: content.owner,
          full: content.chips === place.threshold - 1,
        };
    }
  }

  /** The rows that have cells, each with its cells. */
  const lines = $derived.by(() => {
    const all = cells.flatMap((place): Shown[] => {
      const content = frame.contents[place.vertex];
      return content === undefined
        ? []
        : [shown(place, content, spoken?.[place.vertex] ?? content)];
    });
    return Array.from({ length: rows }, (_, row) =>
      all.filter(({ place }) => place.row === row),
    ).filter((line) => line.length > 0);
  });

  /** A hexagon's outline in its own box (86.6 × 100), and smaller ones for its marks. */
  const HEXAGON = outline({ row: 0, col: 0 }, "hexagonal", 0.92);
  const HEXAGON_PLACED = outline({ row: 0, col: 0 }, "hexagonal", 0.72);
  /** The box of a hexagon, in the units of `outline`: its width is 1. */
  const HEX_BOX = `0 0 1 ${(2 / Math.sqrt(3)).toFixed(4)}`;

  /**
   * The board's proportions: its cells' width to height, and how many gaps (padding included)
   * lie across and down it.
   */
  const shape = $derived(
    hex
      ? { ratio: (2 * Math.sqrt(3) * (cols + 0.5)) / (3 * rows + 1), across: 2, down: 2 }
      : { ratio: cols / rows, across: cols + 1, down: rows + 1 },
  );

  /** The board with what floats over it, which is placed relative to it. */
  let holder = $state<HTMLElement>();
  /** The controls floating over the board, while there are any. */
  let float = $state<HTMLElement>();
  /** Where the floating controls sit in `holder`, once measured. */
  let floated = $state<Point>();

  /** The box of `element` in `holder`'s coordinates. */
  function boxIn(element: Element, origin: DOMRect): Box {
    const { left, top, width, height } = element.getBoundingClientRect();
    return { left: left - origin.left, top: top - origin.top, width, height };
  }

  // The floating controls follow their cell, measured on the page, when the board is resized.
  $effect(() => {
    const anchor = floating?.anchor;
    const place = cells.find((cell) => cell.vertex === anchor);
    if (holder === undefined || grid === undefined || float === undefined || place === undefined) {
      floated = undefined;
      return;
    }
    const [within, board, over] = [holder, grid, float];
    const cell = board.querySelector(
      `[data-row="${String(place.row)}"][data-col="${String(place.col)}"]`,
    );
    const measure = (): void => {
      const origin = within.getBoundingClientRect();
      floated =
        cell === null
          ? undefined
          : floatOver(boxIn(cell, origin), boxIn(board, origin), over.getBoundingClientRect(), 6);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(within);
    observer.observe(over);
    return () => {
      observer.disconnect();
    };
  });

  /** The kind of pointer last pressed on the board ("mouse", "pen", "touch"), if any. */
  let pressedWith: string | undefined;
  /**
   * Whether the cell pointed at was reported from the keyboard's focus, which then takes it back
   * when it leaves the board: not a focus that a click or a tap gave a cell, which points at
   * nothing.
   */
  let focusPointed = false;

  function onkeydown(event: KeyboardEvent): void {
    const navigation = navigationOf(event);
    if (navigation === undefined || focused === undefined) {
      return;
    }
    event.preventDefault();
    const to = navigate(focused, navigation, layout);
    if (to !== undefined) {
      cursor = to;
      focusCell(to);
    }
  }
</script>

<div
  bind:this={holder}
  class="holder"
  style:--accent={current === undefined ? undefined : playerColour(current)}
  style:--hint={hinted === undefined ? undefined : playerColour(hinted.mover)}
  style:--played={played === undefined ? undefined : playerColour(played.mover)}
>
  <div
    bind:this={grid}
    class={[
      "board",
      hex ? "hex" : "square",
      { skippable: onclick !== undefined, faded, coordinates },
    ]}
    role="grid"
    tabindex="-1"
    aria-label={faded ? "Board, preview" : "Board"}
    aria-rowcount={rows}
    aria-colcount={cols}
    style:--rows={rows}
    style:--cols={cols}
    style:--ratio={shape.ratio}
    style:--across={shape.across}
    style:--down={shape.down}
    {onkeydown}
    onclick={() => onclick?.()}
    onpointerdown={(event) => {
      pressedWith = event.pointerType;
    }}
    onpointerover={(event) => {
      // A finger's touch is no hover: it would point at the cell for the length of a tap only.
      // A gap between cells keeps the cell pointed at: only leaving the board points at none.
      const vertex = vertexAt(event.target);
      if (vertex !== undefined && event.pointerType !== "touch") {
        onpoint?.(vertex);
      }
    }}
    onpointerleave={(event) => {
      if (event.pointerType !== "touch") {
        onpoint?.(undefined);
      }
    }}
    onfocusin={(event) => {
      // Only a focus the player can see, from the keyboard: not one the game moves after a click.
      if (event.target instanceof Element && event.target.matches(":focus-visible")) {
        focusPointed = true;
        onpoint?.(vertexAt(event.target));
      }
    }}
    onfocusout={(event) => {
      if (focusPointed && vertexAt(event.relatedTarget) === undefined) {
        focusPointed = false;
        onpoint?.(undefined);
      }
    }}
  >
    {#if coordinates}
      <div class="labels columns" aria-hidden="true">
        {#each { length: cols }, col (col)}
          <span style:grid-column={hex ? `${String(2 * col + 1)} / span 2` : String(col + 1)}>
            {columnName(col)}
          </span>
        {/each}
      </div>
      <div class="labels rows" aria-hidden="true">
        {#each { length: rows }, row (row)}
          <span style:grid-row={hex ? `${String(3 * row + 1)} / span 4` : String(row + 1)}>
            {rowName(row)}
          </span>
        {/each}
      </div>
    {/if}
    {#each lines as line (line[0]?.place.row)}
      <div class="row" role="row" aria-rowindex={(line[0]?.place.row ?? 0) + 1}>
        {#each line as cell (cell.place.vertex)}
          <div
            class="gridcell"
            role="gridcell"
            aria-colindex={cell.place.col + 1}
            style:grid-row={cell.area.row}
            style:grid-column={cell.area.col}
          >
            <button
              type="button"
              class={[
                "cell",
                {
                  playable: cell.playable,
                  owned: cell.owner !== undefined,
                  full: cell.full,
                  suggested: ranks.get(cell.place.vertex) !== undefined,
                  hinted: ownHint && hints.has(cell.place.vertex),
                  played: played?.vertex === cell.place.vertex,
                },
              ]}
              style:--owner={cell.owner === undefined ? undefined : playerColour(cell.owner)}
              data-vertex={cell.place.vertex}
              data-row={cell.place.row}
              data-col={cell.place.col}
              tabindex={cell.place.row === focused?.row && cell.place.col === focused.col ? 0 : -1}
              aria-label={cell.label}
              aria-disabled={!cell.playable}
              onfocus={() => (cursor = { row: cell.place.row, col: cell.place.col })}
              onclick={(event) => {
                // A click from a pointer counts (`detail`), not one from Enter or Space.
                if (event.detail > 0 && pressedWith === "touch") {
                  ontap?.(cell.place.vertex);
                }
                if (cell.playable) {
                  onpick(cell.place.vertex);
                }
              }}
            >
              {#if hex}
                <svg class="tile" viewBox={HEX_BOX} aria-hidden="true">
                  <path class="shape" d={HEXAGON} />
                  {#if frame.placed === cell.place.vertex}
                    <path class="placed" d={HEXAGON_PLACED} />
                  {/if}
                  {#if played?.vertex === cell.place.vertex}
                    <path class="played" d={HEXAGON} />
                  {/if}
                  {#if hints.has(cell.place.vertex)}
                    <path class="hint" d={HEXAGON} />
                  {:else if ranks.get(cell.place.vertex) !== undefined}
                    <path class="suggest" d={HEXAGON} />
                  {/if}
                  {#key frame}
                    {#if frame.fired.has(cell.place.vertex)}
                      <path class="fired" d={HEXAGON} />
                    {/if}
                    {#if frame.captured.has(cell.place.vertex)}
                      <path class="captured" d={HEXAGON} />
                    {/if}
                  {/key}
                </svg>
              {/if}
              <CellFace
                threshold={cell.place.threshold}
                content={cell.content}
                ghost={cell.playable
                  ? current
                  : played?.vertex === cell.place.vertex
                    ? played.mover
                    : undefined}
              />
              {#if ranks.get(cell.place.vertex) !== undefined}
                <span class="badge">{ranks.get(cell.place.vertex)}</span>
              {:else if ranks.has(cell.place.vertex)}
                <span class="badge dot"></span>
              {/if}
              {#if !hex}
                {#if frame.placed === cell.place.vertex}
                  <span class="mark placed"></span>
                {/if}
                {#if played?.vertex === cell.place.vertex}
                  <span class="mark played"></span>
                {/if}
                {#if hints.has(cell.place.vertex)}
                  <span class="mark hint"></span>
                {:else if ranks.get(cell.place.vertex) !== undefined}
                  <span class="mark suggest"></span>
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
              {/if}
            </button>
          </div>
        {/each}
      </div>
    {/each}
  </div>
  {#if floating !== undefined}
    <div
      bind:this={float}
      class="floating"
      style:left={floated === undefined ? undefined : `${String(floated.x)}px`}
      style:top={floated === undefined ? undefined : `${String(floated.y)}px`}
      style:visibility={floated === undefined ? "hidden" : undefined}
    >
      {@render floating.controls()}
    </div>
  {/if}
</div>

<style>
  /* As wide as the stage: the board centres itself in it, and what floats is placed in it. */
  .holder {
    position: relative;
  }

  /* Only the controls take clicks: around them, a click reaches the cell beneath. */
  .floating {
    position: absolute;
    z-index: 2;
    pointer-events: none;
  }

  .floating :global(:is(button, input, select, a)) {
    pointer-events: auto;
  }

  .board {
    --gap: 3px;
    /* Room for the coordinates, along the top and the left edge, when they are shown. */
    --label: 0px;
    position: relative;
    display: grid;
    gap: var(--gap);
    box-sizing: border-box;
    /* As wide as the container allows, and as high (or, outside a size container, as the
       window): the cells take the height left after the gaps, the padding and the border
       (`--down` gaps and 6px), in the board's ratio of width to height, `--ratio`. */
    width: min(
      100%,
      calc(
        (100cqh - var(--down) * var(--gap) - 6px - var(--label)) * var(--ratio) + var(--across) *
          var(--gap) + 6px + var(--label)
      ),
      calc(var(--cols) * 5rem + var(--label))
    );
    margin-inline: auto;
    padding: calc(var(--gap) + var(--label)) var(--gap) var(--gap) calc(var(--gap) + var(--label));
    border: 3px solid var(--accent, var(--cell-border));
    border-radius: 10px;
    background: var(--board-bg);
    touch-action: manipulation;
    transition: border-color 200ms;
  }

  /* One track per square, the rows as high as the cells (also a row of holes only). */
  .square {
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-template-rows: repeat(var(--rows), 1fr);
  }

  /* Half a hexagon per column track, a quarter per row track; the gaps are in the shapes. */
  .hex {
    grid-template-columns: repeat(calc(2 * var(--cols) + 1), minmax(0, 1fr));
    grid-template-rows: repeat(calc(3 * var(--rows) + 1), 1fr);
    gap: 0;
  }

  .board:focus {
    outline: none;
  }

  .board.coordinates {
    --label: 1.1rem;
  }

  /* The coordinates: on the same tracks as the cells, in the board's quiet style. */
  .labels {
    position: absolute;
    display: grid;
    color: var(--muted);
    font-size: 0.7rem;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }

  .labels span {
    display: grid;
    place-items: center;
  }

  .columns {
    top: 0;
    right: var(--gap);
    left: calc(var(--gap) + var(--label));
    height: calc(var(--label) + var(--gap));
  }

  .rows {
    top: calc(var(--gap) + var(--label));
    bottom: var(--gap);
    left: 0;
    width: calc(var(--label) + var(--gap));
  }

  .square .columns {
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    column-gap: var(--gap);
  }

  .square .rows {
    grid-template-rows: repeat(var(--rows), 1fr);
    row-gap: var(--gap);
  }

  .hex .columns {
    grid-template-columns: repeat(calc(2 * var(--cols) + 1), minmax(0, 1fr));
  }

  .hex .rows {
    grid-template-rows: repeat(calc(3 * var(--rows) + 1), 1fr);
  }

  .row {
    display: contents;
  }

  .gridcell {
    aspect-ratio: 1;
    min-width: 0;
  }

  /* A hexagon's width to its height. */
  .hex .gridcell {
    aspect-ratio: 0.866;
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

  .square .cell.owned {
    background: color-mix(in srgb, var(--owner) var(--tint), var(--cell-bg));
  }

  /* One chip below the threshold: the next chip makes it fire. */
  .square .cell.full {
    border: 3px solid var(--owner);
  }

  .cell.playable {
    cursor: pointer;
  }

  /* Hovered, a playable cell takes the mover's colour and shows the chip it would get: only where
     there is hover, since a tap leaves a hover behind on what it touched. Focused from the
     keyboard, it shows the chip anyway. */
  @media (hover: hover) {
    .square .cell.playable:hover {
      border-color: var(--accent, var(--cell-border));
    }

    .square .cell.full.playable:hover {
      border-color: var(--owner);
    }

    .cell.playable:hover :global(.ghost) {
      opacity: 0.4;
    }
  }

  .cell.playable:focus-visible :global(.ghost) {
    opacity: 0.4;
  }

  .square .cell:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
    z-index: 1;
  }

  /* A hexagon takes clicks within its shape only, and draws its own edge, the focus included. */
  .hex .cell {
    border: none;
    border-radius: 0;
    background: none;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
  }

  .hex .cell:focus-visible {
    outline: none;
  }

  .tile {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .tile path {
    vector-effect: non-scaling-stroke;
  }

  .shape {
    fill: var(--cell-bg);
    stroke: var(--cell-border);
    stroke-width: 1px;
  }

  .owned .shape {
    fill: color-mix(in srgb, var(--owner) var(--tint), var(--cell-bg));
  }

  .full .shape {
    stroke: var(--owner);
    stroke-width: 3px;
  }

  @media (hover: hover) {
    .playable:hover .shape {
      stroke: var(--accent, var(--cell-border));
    }

    .full.playable:hover .shape {
      stroke: var(--owner);
    }
  }

  .cell:focus-visible .shape {
    stroke: var(--focus);
    stroke-width: 3px;
  }

  .tile .placed {
    fill: none;
    stroke: var(--placed-ring);
    stroke-width: 2px;
    stroke-dasharray: 2 3;
  }

  .tile .played {
    fill: none;
    stroke: var(--played);
    stroke-width: 3px;
    stroke-dasharray: 5 3;
  }

  .tile .hint {
    fill: color-mix(in srgb, var(--hint, var(--fg)) 16%, transparent);
    stroke: var(--hint, var(--fg));
    stroke-width: 3px;
  }

  .tile .suggest {
    fill: color-mix(in srgb, var(--accent) 7%, transparent);
    stroke: color-mix(in srgb, var(--accent) 55%, transparent);
    stroke-width: 2px;
  }

  .tile .fired {
    fill: transparent;
    animation: hex-fire 320ms ease-out both;
  }

  .tile .captured {
    fill: none;
    stroke-width: 3px;
    animation: hex-capture 360ms steps(2, jump-none) both;
  }

  .mark {
    position: absolute;
    inset: -1px;
    border-radius: 6px;
    pointer-events: none;
  }

  .mark.placed {
    inset: 3px;
    border: 2px dotted var(--placed-ring);
    border-radius: 4px;
  }

  /* A move suggested by the analysis: a soft glow in the mover's colour, its ghost chip shown. */
  .mark.suggest {
    inset: 1px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }

  /* The move played from the position shown, in a review: a dashed ring in its mover's colour. */
  .mark.played {
    inset: 1px;
    border: 3px dashed var(--played);
    border-radius: 6px;
  }

  .cell.played :global(.ghost) {
    opacity: 0.75;
  }

  /* A cell pointed at from the analysis panel: lit in the mover's colour. */
  .mark.hint {
    inset: 0;
    border: 3px solid var(--hint, var(--fg));
    border-radius: 6px;
    background: color-mix(in srgb, var(--hint, var(--fg)) 16%, transparent);
    box-shadow: 0 0 10px 2px color-mix(in srgb, var(--hint, var(--fg)) 45%, transparent);
  }

  .cell.suggested :global(.ghost) {
    opacity: 0.3;
  }

  .cell.hinted :global(.ghost) {
    opacity: 0.6;
  }

  /* The rank of a suggested move, in a corner; like every mark, it takes no clicks. */
  .badge {
    position: absolute;
    top: 6%;
    right: 6%;
    display: grid;
    place-items: center;
    min-width: 1.1rem;
    height: 1.1rem;
    border-radius: 0.55rem;
    background: var(--accent, var(--fg));
    color: var(--cell-bg);
    font-size: 0.7rem;
    font-weight: 700;
    pointer-events: none;
  }

  /* One of a long run of equally good moves: a dot, which cannot be taken for a chip. */
  .badge.dot {
    width: min(0.45rem, 14%);
    min-width: 0;
    height: auto;
    aspect-ratio: 1;
    opacity: 0.8;
  }

  .hex .badge {
    top: 22%;
    right: 18%;
  }

  .mark.fired {
    animation: fire 320ms ease-out both;
  }

  .mark.captured {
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

  @keyframes hex-fire {
    from {
      fill: color-mix(in srgb, var(--accent) 60%, transparent);
    }
    to {
      fill: transparent;
    }
  }

  @keyframes hex-capture {
    from {
      stroke: var(--owner, var(--accent));
    }
    to {
      stroke: transparent;
    }
  }

  /* A move previewed, not made: its colours faded, so that it does not pass for the game. */
  .faded .cell :global(.face) {
    opacity: 0.55;
  }

  .square.faded .cell.owned {
    background: color-mix(in srgb, var(--owner) calc(var(--tint) / 2), var(--cell-bg));
  }

  .faded .owned .shape {
    fill: color-mix(in srgb, var(--owner) calc(var(--tint) / 2), var(--cell-bg));
  }

  .square.faded .cell.full {
    border-color: color-mix(in srgb, var(--owner) 50%, var(--cell-bg));
  }

  .faded .full .shape {
    stroke: color-mix(in srgb, var(--owner) 50%, var(--cell-bg));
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
    .mark.fired {
      animation: none;
      outline: 2px dashed var(--accent);
      outline-offset: -5px;
    }

    .mark.captured {
      animation: none;
      outline: 3px solid var(--owner, var(--accent));
      outline-offset: -3px;
    }

    .tile .fired {
      animation: none;
      fill: none;
      stroke: var(--accent);
      stroke-width: 2px;
      stroke-dasharray: 4 3;
    }

    .tile .captured {
      animation: none;
      stroke: var(--owner, var(--accent));
    }

    .board,
    .cell :global(.ghost) {
      transition: none;
    }
  }
</style>
