<!--
  A card of the analysis panel's tree (docs/design/analysis-mode.md), drawn where the layout puts
  it: the position on the board (the root), a move, a run of equal moves (as one card, or as the
  header of its moves once opened) or a "show all". A move's card shows the board it leads to in
  miniature, the cell's name and what the move does in the game's words, how it compares with the
  best move there, and the outcome as a tug-of-war bar between you and the others, whose range is
  the spread of the replies. Decided outcomes wear a crown, or a broken one.

  The card is presentational: the panel handles its clicks, keys, hovering and focus by delegation,
  through `data-id` and `data-action`. It is a treeitem of the panel's tree, except the root.
-->
<script lang="ts">
  import {
    effectText,
    outcomeText,
    relativeText,
    scoreText,
    scoreWords,
    tieText,
  } from "./analysis-text";
  import MiniBoard from "./board/MiniBoard.svelte";
  import type { Content, Player, Score, Spread, Vertex } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { type MiniGeometry, type Shape, rememberedBoard } from "./mini-board";
  import { barOf, scaleFor } from "./outcome-bar";
  import { playerColour, playerTitle } from "./players";
  import type { Item } from "./tree-outline";

  let {
    item,
    shape,
    now,
    you,
    them,
    nameOf,
    placeOf,
    tabbable,
    lit,
    playable,
    reacting,
  }: {
    /** The item, or undefined for the root: the position on the board. */
    item: Item | undefined;
    shape: Shape;
    /** What the board holds at the tree's origin, for the root. */
    now: readonly Content[];
    /** The player whose point of view the outcome takes. */
    you: Player;
    /** The only other player, whose colour the other side of the bar takes, if there is one. */
    them: Player | undefined;
    /** A cell's short name. */
    nameOf: (vertex: Vertex) => string;
    /** A cell's place, in words. */
    placeOf: (vertex: Vertex) => string;
    /** Whether it has the tree's tab stop. */
    tabbable: boolean;
    /** Whether its cell is pointed at on the board, or its move previewed there. */
    lit: boolean;
    /**
     * Whether its move is one you could play from here (the panel hides its button off your
     * turn); for a run of your moves, its first, the search's choice among them.
     */
    playable: boolean;
    /** The mini board of its reaction being played, if it is. */
    reacting: MiniGeometry | undefined;
  } = $props();

  /** The scale of the bars, for the board's size. */
  const scale = $derived(scaleFor(shape.cells.length));

  /** The bar of a score whose replies spread so. */
  function bar(score: Score, spread: Spread) {
    return barOf(score, spread, scale);
  }

  /** The crown of a decided score, for the player who moves: theirs, or broken. */
  function crownOf(score: Score, mover: Player): "crown" | "brokenCrown" | undefined {
    const win = mover === you ? "won" : "lost";
    switch (score.kind) {
      case "won":
      case "lost":
        return score.kind === win ? "crown" : "brokenCrown";
      case "estimate":
        return undefined;
    }
  }

  /** The spread of the replies in words, after a comma; nothing if not measured. */
  function spokenSpread(spread: Spread): string {
    return spread.kind === "measured"
      ? `, replies from ${scoreText(spread.worst)} to ${scoreText(spread.best)}`
      : "";
  }

  /** The words of a move, for its accessible name. */
  function spokenMove(it: Extract<Item, { kind: "move" }>): string {
    const effect = effectText(it.move.effect);
    const relative = relativeText(it.move.score, it.best, it.mover === you);
    return `${playerTitle(it.mover)} at ${placeOf(it.move.vertex)}${effect === undefined ? "" : `, ${effect}`}: ${relative}, ${scoreWords(it.move.score)}${spokenSpread(it.move.spread)}`;
  }

  /** How many of a run's cells its name says, before "and N more". */
  const SPOKEN_CELLS = 3;

  /**
   * The words of a run of equal moves, for its accessible name: whose, how many, how good next to
   * the best there, the outcome, and (`cells`) its first few cells.
   */
  function spokenRun(it: Extract<Item, { kind: "tie" }>, cells: boolean): string {
    const first = it.moves[0];
    const judged =
      first === undefined
        ? ""
        : `, ${relativeText(first.score, it.best, it.mover === you)}, ${scoreWords(first.score)}${spokenSpread(first.spread)}`;
    const named = it.moves.slice(0, SPOKEN_CELLS).map((move) => placeOf(move.vertex));
    const more = it.moves.length - named.length;
    const where = cells
      ? `: ${named.join("; ")}${more > 0 ? `; and ${String(more)} more` : ""}`
      : "";
    return `${playerTitle(it.mover)}, ${tieText(it.moves.length)}${judged}${where}`;
  }
</script>

{#snippet outcome(score: Score, spread: Spread)}
  {const shown = $derived(bar(score, spread))}
  <span
    class={["bar", shown.decided]}
    title={outcomeText(score, spread)}
    style:--you={playerColour(you)}
    style:--them={them === undefined ? "var(--muted)" : playerColour(them)}
    style:--lean={shown.lean}
  >
    <span class="track"><span class="ours"></span></span>
    {#if shown.range !== undefined}
      <span
        class="range"
        style:left="{String(shown.range.from * 100)}%"
        style:width="{String((shown.range.to - shown.range.from) * 100)}%"
      ></span>
    {/if}
    {#if shown.decided === undefined}<span class="marker"></span>{/if}
  </span>
{/snippet}

{#snippet judged(score: Score, best: Score, mover: Player)}
  {const crown = $derived(crownOf(score, mover))}
  <span class={["relative", { best: relativeText(score, best, mover === you) === "best" }]}>
    {#if crown !== undefined}<span class={["crown", crown]} style:color={playerColour(mover)}>
        <Icon name={crown} />
      </span>{/if}{relativeText(score, best, mover === you)}
  </span>
{/snippet}

{#if item === undefined}
  <div class="card root" aria-hidden="true">
    <span class="board">
      <MiniBoard geometry={rememberedBoard(shape, now, undefined)} mover={undefined} />
    </span>
    <span class="now">Now</span>
  </div>
{:else if item.kind === "move"}
  <div
    class={["card", "move", { lit, earlier: item.earlier, open: item.mode === "expanded" }]}
    role="treeitem"
    data-id={item.id}
    tabindex={tabbable ? 0 : -1}
    aria-level={item.level}
    aria-posinset={item.posinset}
    aria-setsize={item.setsize}
    aria-expanded={item.openable ? item.showing : undefined}
    aria-selected={tabbable}
    aria-label={spokenMove(item)}
    aria-keyshortcuts={playable ? "P F" : item.openable ? "F" : undefined}
    style:--mover={playerColour(item.mover)}
  >
    <span class="board">
      <MiniBoard
        geometry={reacting ?? rememberedBoard(shape, item.move.board.contents, item.move.vertex)}
        mover={item.mover}
      />
    </span>
    <span class="words">
      <span class="name"><Glyph player={item.mover} />{nameOf(item.move.vertex)}</span>
      {#if effectText(item.move.effect) !== undefined}
        <span class={["effect", { endless: item.move.effect.settling.kind === "endless" }]}>
          {effectText(item.move.effect)}
        </span>
      {/if}
      {@render judged(item.move.score, item.best, item.mover)}
    </span>
    {@render outcome(item.move.score, item.move.spread)}
    {#if playable}
      <button
        type="button"
        class="play"
        data-action="play"
        tabindex="-1"
        title="Play {nameOf(item.move.vertex)}"
        aria-hidden="true"
      >
        <Icon name="explode" />
      </button>
    {:else if item.openable}
      <button
        type="button"
        class="focus"
        data-action="focus"
        tabindex="-1"
        title="Focus"
        aria-hidden="true"
      >
        <Icon name="zoom" />
      </button>
    {/if}
  </div>
{:else if item.kind === "tie" && item.open}
  <div
    class="card tie-head"
    role="treeitem"
    data-id={item.id}
    tabindex={tabbable ? 0 : -1}
    aria-level={item.level}
    aria-posinset={item.posinset}
    aria-setsize={item.setsize}
    aria-expanded="true"
    aria-selected={tabbable}
    aria-label={spokenRun(item, false)}
  >
    <Glyph player={item.mover} />{tieText(item.moves.length)}<span class="twisty">
      <Icon name="chevron" />
    </span>
  </div>
{:else if item.kind === "tie"}
  {const first = $derived(item.moves[0])}
  <div
    class={["card", "move", "tie", { lit }]}
    role="treeitem"
    data-id={item.id}
    tabindex={tabbable ? 0 : -1}
    aria-level={item.level}
    aria-posinset={item.posinset}
    aria-setsize={item.setsize}
    aria-expanded="false"
    aria-selected={tabbable}
    aria-label={spokenRun(item, true)}
    aria-keyshortcuts={playable ? "P" : undefined}
    title={item.moves.map((move) => nameOf(move.vertex)).join(" ")}
    style:--mover={playerColour(item.mover)}
  >
    {#if first !== undefined}
      <span class="board">
        <MiniBoard
          geometry={rememberedBoard(shape, first.board.contents, first.vertex)}
          mover={item.mover}
        />
      </span>
      <span class="words">
        <span class="name run"><Glyph player={item.mover} />{item.moves.length} moves</span>
        <span class="effect">equally good</span>
        {@render judged(first.score, item.best, item.mover)}
      </span>
      {@render outcome(first.score, first.spread)}
      {#if playable}
        <button
          type="button"
          class="play"
          data-action="play"
          tabindex="-1"
          title="Play {nameOf(first.vertex)}, one of these {item.moves.length}"
          aria-hidden="true"
        >
          <Icon name="explode" />
        </button>
      {/if}
    {/if}
  </div>
{:else}
  <div
    class="card more"
    role="treeitem"
    data-id={item.id}
    tabindex={tabbable ? 0 : -1}
    aria-level={item.level}
    aria-posinset={item.posinset}
    aria-setsize={item.setsize}
    aria-selected={tabbable}
    aria-label="Show {item.hidden} more"
  >
    <Icon name="plus" />{item.hidden} more
  </div>
{/if}

<style>
  .card {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--cell-bg);
    color: var(--fg);
    box-shadow: 0 1px 3px var(--shadow);
    cursor: pointer;
    animation: appear 240ms ease-out both;
  }

  @media (prefers-reduced-motion: no-preference) {
    .card {
      transition:
        border-color 150ms,
        box-shadow 150ms,
        opacity 300ms;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .card {
      animation: none;
    }
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  .card:focus {
    outline: none;
  }

  .card:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  .move {
    display: grid;
    grid-template-columns: var(--board-width) 1fr;
    grid-template-rows: 1fr auto;
    gap: 4px 8px;
    padding: 7px 8px 8px;
  }

  /* Lit: its cell is pointed at on the board, or its move previewed. Hovered, the same; only where
     there is hover, since a tap leaves a hover behind on what it touched. */
  .move.lit {
    border-color: var(--mover);
    box-shadow:
      0 0 0 2px color-mix(in srgb, var(--mover) 35%, transparent),
      0 2px 8px var(--shadow);
  }

  @media (hover: hover) {
    .move:hover {
      border-color: var(--mover);
      box-shadow:
        0 0 0 2px color-mix(in srgb, var(--mover) 35%, transparent),
        0 2px 8px var(--shadow);
    }
  }

  .move.open {
    border-color: color-mix(in srgb, var(--mover) 60%, var(--cell-border));
  }

  /* From the study of the last position: shown until the new study reaches it. */
  .move.earlier {
    opacity: 0.6;
  }

  /* A run of equal moves: cards stacked behind the first. */
  .tie {
    box-shadow:
      3px 3px 0 -1px var(--cell-bg),
      3px 3px 0 0 var(--cell-border),
      6px 6px 0 -1px var(--cell-bg),
      6px 6px 0 0 var(--cell-border);
  }

  .board {
    display: block;
    min-height: 0;
  }

  .words {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    font-size: 0.8rem;
    line-height: 1.2;
  }

  .name {
    display: flex;
    align-items: center;
    gap: 3px;
    overflow: hidden;
    font-size: 0.95rem;
    font-weight: 700;
    white-space: nowrap;
  }

  .effect {
    color: var(--muted);
  }

  /* A run's count is longer than a cell's name. */
  .name.run {
    font-size: 0.8rem;
    white-space: nowrap;
  }

  .effect.endless {
    color: var(--mover);
    font-weight: 700;
  }

  .relative {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-top: auto;
    font-size: 0.85rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .relative.best {
    color: var(--mover);
  }

  .crown {
    display: inline-grid;
    font-size: 0.8rem;
  }

  .crown :global(.icon) {
    fill: color-mix(in srgb, currentColor 25%, transparent);
  }

  /* The tug of war: your colour from the left up to the knob, the others' beyond it; the range of
     the replies, from the worst to the best, as a bracket over it. */
  .bar {
    position: relative;
    grid-column: 1 / -1;
    height: 8px;
    margin: 0 4px;
  }

  .track {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: 4px;
    background: color-mix(in srgb, var(--them) 75%, var(--cell-bg));
  }

  .ours {
    position: absolute;
    inset: 0 auto 0 0;
    width: calc(var(--lean) * 100%);
    background: var(--you);
  }

  .range {
    position: absolute;
    top: -3px;
    bottom: -3px;
    min-width: 4px;
    box-sizing: border-box;
    border: 2px solid var(--fg);
    border-radius: 4px;
    background: color-mix(in srgb, var(--cell-bg) 35%, transparent);
    transform: translateX(-2px);
  }

  .marker {
    position: absolute;
    top: 50%;
    left: calc(var(--lean) * 100%);
    width: 12px;
    height: 12px;
    box-sizing: border-box;
    border: 2px solid var(--cell-bg);
    border-radius: 50%;
    background: var(--fg);
    box-shadow: 0 0 0 1px var(--fg);
    transform: translate(-50%, -50%);
  }

  .bar.won .track {
    background: var(--you);
  }

  .bar.lost .track {
    background: var(--them);
  }

  @media (prefers-reduced-motion: no-preference) {
    .ours,
    .marker {
      transition:
        width 400ms ease,
        left 400ms ease;
    }
  }

  .root {
    display: grid;
    grid-template-rows: 1fr auto;
    gap: 4px;
    padding: 8px;
    border-width: 2px;
    border-color: var(--fg);
    cursor: default;
  }

  .now {
    font-size: 0.8rem;
    font-weight: 700;
    text-align: center;
  }

  .tie-head {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 10px;
    border-style: dashed;
    border-radius: 14px;
    font-size: 0.75rem;
    font-weight: 600;
  }

  .tie-head .twisty {
    display: inline-grid;
    margin-left: auto;
    color: var(--muted);
    transform: rotate(-90deg);
  }

  .more {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    border-style: dashed;
    border-radius: 17px;
    color: var(--muted);
    font-size: 0.8rem;
  }

  @media (hover: hover) {
    .more:hover,
    .tie-head:hover {
      border-color: var(--fg);
      color: var(--fg);
    }
  }

  .play,
  .focus {
    position: absolute;
    top: -10px;
    right: -10px;
    display: inline-grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 2px solid var(--cell-bg);
    border-radius: 50%;
    box-shadow: 0 1px 4px var(--shadow);
    cursor: pointer;
  }

  .play {
    background: var(--mover);
    color: var(--cell-bg);
  }

  @media (hover: hover) {
    .play:hover {
      transform: scale(1.1);
    }
  }

  .focus {
    background: var(--cell-bg);
    border-color: var(--cell-border);
    color: var(--muted);
    cursor: zoom-in;
    opacity: 0;
  }

  .move:focus-visible .focus {
    opacity: 1;
  }

  @media (hover: hover) {
    .move:hover .focus {
      opacity: 1;
    }
  }

  @media (hover: none) {
    .focus {
      opacity: 1;
    }
  }

  /* Under a finger they would be too small to tap [ref:tap-size]: the panel's strip has the
     selected card's Play and Focus, as large as a tap needs. */
  @media (pointer: coarse) {
    .play,
    .focus {
      display: none;
    }
  }
</style>
