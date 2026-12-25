<!--
  The review of a finished game (docs/design/analysis-mode.md, "Analysing a finished game"): the
  analysis mode's screen, the board with its coordinates and hints and the tree panel, over a game
  already played. The review steps through the game (the buttons, ← and →, Home and End, or a
  click on the chart): the board shows the position before the move selected, with the move played
  marked, and the panel the analysis of that position for the player who was to move. Each move
  is rated against the best the study of its position found, by the rater, in the background, the
  move selected first; the chart of the advantage fills in as it goes. The end, after the last
  move, sums up each player's moves and lists their worst. Nothing here changes the game, and
  nothing is sent: an online game was left when its review opened.
-->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import AdvantageChart from "./AdvantageChart.svelte";
  import AnalysisPanel from "./AnalysisPanel.svelte";
  import { cellName, ratingText, ratingWords, reviewStepText } from "./analysis-text";
  import { type Command, type Hint, type Path, keyOf, suggested } from "./analysis-tree";
  import type { Analyst } from "./analyst.svelte";
  import BoardView from "./board/BoardView.svelte";
  import type { GameView, MoveReport, Player, Setup, Vertex } from "./engine";
  import { NO_VERTICES, restingFrame } from "./frame";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { winnerOf } from "./match.svelte";
  import { scaleFor } from "./outcome-bar";
  import type { Mode } from "./play.svelte";
  import { playerColour, playerName, playerTitle } from "./players";
  import { type Rater, standingOf } from "./rater.svelte";
  import { type Step, chartOf, isBest, reviewKey, stepped, summaryOf } from "./review";
  import { endReason, resultText } from "./rules-text";
  import Scoreboard from "./Scoreboard.svelte";
  import type { Motion } from "./timeline";
  import Toolbar from "./Toolbar.svelte";

  let {
    review,
    analyst,
    rater,
    replay,
    rehearse,
    motion,
    onhome,
    onnewgame,
    onback,
  }: {
    /** The review: the game, the player here, if any, and the mode it was opened from. */
    review: Extract<Mode, { kind: "review" }>;
    /** The review's analyst, which keeps the tree its panel shows. */
    analyst: Analyst;
    /** The review's rater, which rates every move in the background. */
    rater: Rater;
    /** The views of the game of `setup` after each prefix of `moves`, if they are accepted. */
    replay: (setup: Setup, moves: readonly Vertex[]) => readonly GameView[] | undefined;
    /** What the last of `moves` does in the game of `setup` after the others, if they are legal. */
    rehearse: (setup: Setup, moves: readonly Vertex[]) => MoveReport | undefined;
    /** Whether to animate with reduced motion, asked when it matters. */
    motion: () => Motion;
    onhome: () => void;
    /** A new game, where one is offered. */
    onnewgame: (() => void) | undefined;
    /** Back to the game the review was opened from, where it can be. */
    onback: (() => void) | undefined;
  } = $props();

  // The game is fixed for the review's life: App makes a new review for each game.
  const game = untrack(() => review.game);
  const { setup, moves, movers, end } = game;
  /** The number of moves: there is one more position, the end. */
  const count = moves.length;
  /** The board before each move, and at the end. */
  const views = untrack(() => replay(setup, moves)) ?? [];
  const players = views[0]?.players.length ?? 0;
  /** The player the chart's tug of war leans up towards: you, or the first player. */
  const reference = untrack(() => review.you) ?? 0;
  const winner = winnerOf(end);

  /** The position selected: the board before move `selected`, or the end at `count`. */
  let selected = $state(0);
  const view = $derived(views[selected] ?? views[0]);
  /** The player who made the move selected, if a move is selected (not the end). */
  const mover = $derived(selected < count ? movers[selected] : undefined);
  const played = $derived(selected < count ? moves[selected] : undefined);

  /** The cells of the move pointed at in the panel, lit on the board. */
  let hinted = $state.raw<Hint>();
  /** The cell pointed at on the board, hovered or focused: the panel lights its card. */
  let pointed = $state<Vertex>();
  /**
   * The cell last tapped on the board by a finger, which does not hover: the panel lights its card
   * while nothing is pointed at, until the next tap (the same cell again lets it go) or step.
   */
  let tapped = $state<Vertex>();

  /** The board's shape, for the panel's mini boards. */
  const shape = ((first: GameView | undefined) => ({
    rows: first?.rows ?? 0,
    cols: first?.cols ?? 0,
    tiling: first?.tiling.kind ?? "square",
    cells: (first?.cells ?? []).map(({ vertex, row, col, threshold }) => ({
      vertex,
      row,
      col,
      threshold,
    })),
  }))(views[0]);

  /** A cell's name, as the analysis names it. */
  function nameOf(vertex: Vertex | undefined): string {
    const cell = vertex === undefined ? undefined : shape.cells[vertex];
    return cell === undefined ? "" : cellName(cell);
  }

  /** The only other player than `player`, in a game of two. */
  function otherOf(player: Player | undefined): Player | undefined {
    return players === 2 && player !== undefined ? (player === 0 ? 1 : 0) : undefined;
  }

  const marks = $derived(rater.marks);
  /** Where the rating of the move selected stands, if a move is selected. */
  const standing = $derived(
    selected < count ? standingOf(marks[selected], rater.failure) : undefined,
  );
  const judged = $derived(standing?.kind === "rated" ? standing.judged : undefined);

  const columns = $derived(
    chartOf({
      values: marks.map((known) => (known?.kind === "rated" ? known.judged.best : undefined)),
      movers,
      players,
      reference,
      winner,
      scale: scaleFor(shape.cells.length),
    }),
  );

  const summary = $derived(
    summaryOf(
      marks.map((known) => (known?.kind === "rated" ? known.judged.rating : undefined)),
      movers,
      players,
    ),
  );

  /** Where the review stands, in words: the chart's value and the live region's text. */
  const said = $derived(
    reviewStepText(
      selected,
      count,
      mover === undefined || played === undefined
        ? undefined
        : {
            mover: playerTitle(mover),
            cell: nameOf(played),
            rated:
              judged !== undefined
                ? { kind: "rated", rating: judged.rating, best: nameOf(judged.bestMove) }
                : { kind: standing?.kind === "unrated" ? "unrated" : "pending" },
          },
      `${endReason(end, count)}. ${resultText(end)}.`,
    ),
  );

  /** The moves suggested on the board: the best of the position selected, as the panel ranks them. */
  const suggestions = $derived.by(() => {
    const root = analyst.tree?.children.get(keyOf([]));
    return selected < count && root?.kind === "ranked" ? suggested(root.moves) : [];
  });

  /** Steps through the game. */
  function go(step: Step): void {
    selected = stepped(selected, step, count + 1);
    keepFocus();
  }

  /**
   * Keeps the focus in the review when what held it goes: a step button that a step disables (at
   * either end of the game), or an entry of the summary, gone with it once a move is selected. The
   * chart takes it, where the arrows step on. The browser moves the focus off a disabled control
   * only at its next rendering, hence the test for `:disabled`.
   */
  function keepFocus(): void {
    void tick().then(() => {
      const held = document.activeElement;
      if (held === null || held === document.body || held.matches(":disabled")) {
        root?.querySelector<HTMLElement>("[role=slider]")?.focus();
      }
    });
  }

  // The rater starts with the review, and the review's workers stop when it is left.
  onMount(() => {
    rater.start(game);
    void tick().then(() => {
      root?.querySelector<HTMLElement>("[role=slider]")?.focus();
    });
    return () => {
      rater.stop();
      analyst.stop();
    };
  });

  // The panel studies the position selected, for its mover; the rater rates its move first.
  $effect(() => {
    const index = selected;
    const viewer = mover;
    untrack(() => {
      hinted = undefined;
      tapped = undefined;
      if (viewer !== undefined) {
        analyst.show({ setup, history: moves.slice(0, index), viewer });
        rater.select(index);
      } else {
        analyst.freeze();
      }
    });
  });

  /** The review's element. */
  let root = $state<HTMLElement>();

  /**
   * The review's keys, anywhere but where they mean something else: not while a popover is open,
   * nor for a key already taken (`defaultPrevented`), nor in a field, the board, the tree or
   * anywhere in the analysis panel, whose buttons and tree have keys of their own.
   */
  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || document.querySelector(":popover-open") !== null) {
      return;
    }
    const target = event.target;
    if (
      target instanceof Element &&
      target.closest("input, textarea, select, [role=grid], [role=tree], .analysis") !== null
    ) {
      return;
    }
    const step = reviewKey(event);
    if (step !== undefined) {
      event.preventDefault();
      go(step);
    }
  }
</script>

<svelte:window {onkeydown} />

<main bind:this={root} class="review">
  <h1 class="visually-hidden">Chain Reaction: review of the game</h1>
  <div class="play">
    <header class="bar">
      <Scoreboard
        players={view?.players ?? []}
        current={mover}
        skipped={new Set()}
        out={new Set(view?.out ?? [])}
        winner={selected === count ? winner : undefined}
        seats={undefined}
      />
      <Toolbar
        leaves={false}
        invitation={undefined}
        stoppable={false}
        canReplay={false}
        canUndo={false}
        rule={setup.endRule}
        {onhome}
        {onnewgame}
        onundo={undefined}
        onreplay={undefined}
        onskip={undefined}
        {onback}
      />
    </header>
    <section class="scrub" aria-label="Moves of the game">
      <div class="steps">
        <button
          type="button"
          class="step"
          title="First move"
          aria-label="First move"
          aria-keyshortcuts="Home"
          disabled={selected === 0}
          onclick={() => {
            go("first");
          }}
        >
          <Icon name="first" />
        </button>
        <button
          type="button"
          class="step"
          title="Previous move"
          aria-label="Previous move"
          aria-keyshortcuts="ArrowLeft"
          disabled={selected === 0}
          onclick={() => {
            go("previous");
          }}
        >
          <Icon name="previous" />
        </button>
        <p class="where">
          {#if selected < count}
            Move <strong>{selected + 1}</strong> of {count}
          {:else}
            <strong>The end</strong>
          {/if}
        </p>
        <button
          type="button"
          class="step"
          title="Next move"
          aria-label="Next move"
          aria-keyshortcuts="ArrowRight"
          disabled={selected === count}
          onclick={() => {
            go("next");
          }}
        >
          <Icon name="next" />
        </button>
        <button
          type="button"
          class="step"
          title="The end"
          aria-label="The end"
          aria-keyshortcuts="End"
          disabled={selected === count}
          onclick={() => {
            go("last");
          }}
        >
          <Icon name="last" />
        </button>
      </div>
      <p class="move" aria-hidden="true">
        {#if mover !== undefined && played !== undefined}
          <Glyph player={mover} />
          <span>played <strong>{nameOf(played)}</strong></span>
          {#if judged !== undefined}
            <span
              class={["rating", { good: isBest(judged.rating) }]}
              style:--mover={playerColour(mover)}
            >
              {#if isBest(judged.rating)}<Icon name="best" />{/if}
              {ratingText(judged.rating)}
            </span>
            {#if !isBest(judged.rating)}
              <span class="better">best {nameOf(judged.bestMove)}</span>
            {/if}
          {:else if standing?.kind === "unrated"}
            <span class="better"><Icon name="warning" />{standing.message}</span>
          {:else}
            <span class="better"><span class="spinner"></span>rating…</span>
          {/if}
        {:else}
          {#if winner !== undefined}<Glyph player={winner} />{/if}
          <span>{resultText(end)}</span>
          <span class="better">{endReason(end, count)}</span>
        {/if}
      </p>
      <AdvantageChart
        {columns}
        {selected}
        duel={players === 2 ? { up: reference, down: otherOf(reference) ?? 1 } : undefined}
        valuetext={said}
        onselect={(index: number) => {
          selected = index;
        }}
        onstep={go}
      />
      <!-- Said while it goes on, and gone once every move is rated, to leave the board room. -->
      {#if rater.failure !== undefined}
        <p class="rated">
          <Icon name="warning" />The moves could not be rated: {rater.failure}
        </p>
      {:else if rater.done < count}
        <p class="rated">
          <span class="spinner" aria-hidden="true"></span>Rating the moves: {rater.done} of {count}
        </p>
      {/if}
    </section>
    <div class="stage">
      {#if view !== undefined}
        <BoardView
          rows={view.rows}
          cols={view.cols}
          tiling={view.tiling}
          cells={view.cells}
          frame={restingFrame(view, selected > 0 ? moves[selected - 1] : undefined)}
          playable={NO_VERTICES}
          current={mover}
          onpick={() => undefined}
          {hinted}
          coordinates
          {suggestions}
          onpoint={(vertex: Vertex | undefined) => {
            pointed = vertex;
          }}
          ontap={(vertex: Vertex) => {
            tapped = tapped === vertex ? undefined : vertex;
          }}
          played={mover === undefined || played === undefined
            ? undefined
            : { vertex: played, mover }}
        />
      {:else}
        <p class="note"><Icon name="warning" />This game could not be replayed.</p>
      {/if}
    </div>
  </div>
  {#if mover !== undefined && view !== undefined}
    <AnalysisPanel
      tree={analyst.tree}
      base={analyst.history}
      progress={analyst.progress}
      failure={analyst.failure}
      live
      you={mover}
      them={otherOf(mover)}
      rule={setup.endRule}
      {shape}
      now={view.cells.map((cell) => cell.content)}
      lit={pointed ?? tapped}
      canPlay={false}
      offersPlay={false}
      motion={motion()}
      onact={(command: Command) => {
        analyst.act(command);
      }}
      onhint={(hint: Hint | undefined) => {
        hinted = hint;
      }}
      onplay={() => undefined}
      rehearse={(path: Path) => rehearse(setup, [...analyst.history, ...path])}
    />
  {:else}
    <aside class="summary" aria-label="Summary">
      <h2>Summary</h2>
      <ul class="players">
        {#each summary as entry (entry.player)}
          <li>
            <p class="who">
              <Glyph player={entry.player} />
              <span>{playerTitle(entry.player)}</span>
              <span class="best">
                {entry.best} best of {entry.rated} rated
                <span class="visually-hidden">moves</span>
              </span>
            </p>
            {#if entry.worst.length > 0}
              <ul class="worst" aria-label="Worst moves of {playerName(entry.player)}">
                {#each entry.worst as index (index)}
                  {const rating = $derived(
                    marks[index]?.kind === "rated" ? marks[index].judged.rating : undefined,
                  )}
                  <li>
                    <button
                      type="button"
                      class="jump"
                      onclick={() => {
                        selected = index;
                        keepFocus();
                      }}
                    >
                      Move {index + 1}, {nameOf(moves[index])}:
                      {rating === undefined ? "" : ratingText(rating)}
                      <span class="visually-hidden">
                        ({rating === undefined ? "" : ratingWords(rating)})
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    </aside>
  {/if}
  <p class="visually-hidden" role="status" aria-live="polite">{said}</p>
</main>

<style>
  /* The analysis mode's layout: the panel below the board on a narrow screen, beside it on a
     wide one (see App.svelte). */
  main {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100dvh;
    max-width: 60rem;
    margin: 0 auto;
    /* Clear of the notch and the home indicator [ref:safe-areas]. */
    padding: max(12px, env(safe-area-inset-top)) max(16px, env(safe-area-inset-right))
      max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }

  /* On a narrow screen the review has the moves' card above the board as well: the card is
     compact there, the board keeps at least 30% of the height (see .stage), and the panel below it
     gives way down to that (it can be collapsed, for a larger board), and the summary takes what it
     needs, scrolling past that. Without the board's share it shrank to a sliver: 117 px high at
     360 × 740 (69 px at the end, its coordinates spilling out), where the analysis mode's is about
     290 px; with it, 222 px, the panel keeping room for its tree (at 360 × 740). */
  .play {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    gap: 10px;
  }

  main :global(.analysis),
  .summary {
    flex: 0 1 auto;
    max-height: 45dvh;
  }

  main :global(.analysis.open) {
    flex-basis: 45dvh;
  }

  @media (min-width: 48rem) {
    main {
      display: grid;
      grid-template-columns: minmax(0, 2fr) minmax(16rem, 1fr);
      gap: 16px;
      max-width: 96rem;
    }

    .play {
      height: 100%;
      min-height: 0;
    }

    .scrub {
      gap: 6px;
      padding: 8px 10px;
    }

    main :global(.analysis),
    .summary {
      max-height: none;
    }
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .scrub {
    display: grid;
    gap: 4px;
    padding: 6px 10px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--pill-bg);
  }

  .steps {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  /* As wide and tall as a tap needs [ref:tap-size]. */
  .step {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    cursor: pointer;
    touch-action: manipulation;
  }

  .step:hover:not(:disabled) {
    border-color: var(--fg);
  }

  .step:disabled {
    color: var(--muted);
    opacity: 0.5;
    cursor: not-allowed;
  }

  .step:focus-visible,
  .jump:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  /* On two lines of equal length, if it needs two (on a 320px screen). */
  .where {
    flex: 1 1 auto;
    margin: 0;
    text-align: center;
    text-wrap: balance;
    font-variant-numeric: tabular-nums;
  }

  .move {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    min-height: 1.6rem;
    margin: 0;
  }

  .move :global(.glyph) {
    width: 1.2em;
    height: 1.2em;
  }

  /* How the move compares with the best: a chip in the mover's colour when it was best. */
  .rating {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 8px;
    border: 1px solid var(--cell-border);
    border-radius: 999px;
    background: var(--cell-bg);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .rating.good {
    border-color: var(--mover);
    background: color-mix(in srgb, var(--mover) 14%, var(--cell-bg));
  }

  .better,
  .rated {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .spinner {
    width: 0.8em;
    height: 0.8em;
    border: 2px solid var(--cell-border);
    border-top-color: var(--fg);
    border-radius: 50%;
    animation: spin 900ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation: none;
    }
  }

  .stage {
    flex: 1 1 0;
    min-height: 30dvh;
    container-type: size;
  }

  @media (min-width: 48rem) {
    .stage {
      min-height: 0;
    }
  }

  .note {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  /* Positioned, so that its hidden words scroll (and clip) with it, not past the page's end. */
  .summary {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    padding: 10px 12px;
    border: 1px solid var(--cell-border);
    border-radius: 16px;
    background: var(--pill-bg);
    overflow: auto;
  }

  .summary h2 {
    margin: 0;
    font-size: 1rem;
  }

  .players,
  .worst {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .worst {
    gap: 4px;
    margin-top: 4px;
  }

  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 0;
    font-weight: 600;
  }

  .who .best {
    color: var(--muted);
    font-weight: 400;
  }

  .jump {
    box-sizing: border-box;
    width: 100%;
    min-height: var(--tap); /* [ref:tap-size] */
    padding: 4px 8px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .jump:hover {
    border-color: var(--fg);
  }
</style>
