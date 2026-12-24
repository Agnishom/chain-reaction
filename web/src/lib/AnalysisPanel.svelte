<!--
  The analysis panel (docs/design/analysis-mode.md): the game tree from the position on the board,
  from the player's point of view. Each position lists its best few moves, ranked by the search,
  each with a picture of the board it leads to and its score; "show all" lists the rest. A move
  opens one level deeper, asked for on demand; focusing a move makes it the panel's root, its
  board shown larger, with a breadcrumb trail back. Hovering or focusing a move outlines its cell
  on the real board. Exploring never changes the game.

  Keyboard: the WAI-ARIA tree pattern, with a roving tab stop (see `keyAction`): the arrows move
  and open, Enter opens or closes a move (or shows all), F focuses one. When the item or crumb with
  the focus goes, the focus moves to what takes its place (see `refocus`), never to the page.

  Outside the player's turn the panel keeps its last tree, dimmed and inert; its header, with the
  collapse button, stays usable. It is not a live region: its updates are not announced. On a
  narrow screen it can be collapsed.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { cellName, scoreText, scoreWords, toneOf } from "./analysis-text";
  import {
    type Command,
    type Path,
    type Tree,
    items,
    keyAction,
    keyOf,
    moreId,
    moveAt,
    moveId,
    refocus,
    shownMoves,
    type Spot,
    trail,
  } from "./analysis-tree";
  import Thumbnail from "./board/Thumbnail.svelte";
  import type { CellView, EndRule, Player, RankedMove, Tiling, Vertex } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { playerName, playerTitle } from "./players";
  import { ruleName } from "./rules-text";

  /** Where a cell is, and its threshold. */
  type Place = Pick<CellView, "vertex" | "row" | "col" | "threshold">;

  let {
    tree,
    failure,
    live,
    you,
    rule,
    rows,
    cols,
    tiling,
    cells,
    onact,
    onhint,
  }: {
    /** The tree of the last position the player was to move in, if any. */
    tree: Tree | undefined;
    /** Why the analysis failed, if it did. */
    failure: string | undefined;
    /** Whether the tree is of the position on the board, the player to move: otherwise dimmed. */
    live: boolean;
    /** The player whose point of view the scores take. */
    you: Player;
    /** The end rule the scores assume. */
    rule: EndRule;
    rows: number;
    cols: number;
    tiling: Tiling;
    /** The cells of the board, in the order of the vertices. */
    cells: readonly Place[];
    /** Does a command to the tree. */
    onact: (command: Command) => void;
    /** Points at the cell of a move on the board, or at none. */
    onhint: (vertex: Vertex | undefined) => void;
  } = $props();

  /** Whether the panel is open: it can be collapsed on a narrow screen only. */
  let open = $state(true);

  const shown = $derived(tree === undefined ? [] : items(tree));
  const crumbs = $derived(tree === undefined ? [] : trail(tree));
  /** The move that leads to the panel's root, if it is not the position on the board. */
  const root = $derived(tree === undefined ? undefined : moveAt(tree, tree.focus));
  /** The player who made that move. */
  const rootMover = $derived.by(() => {
    if (tree === undefined || tree.focus.length === 0) {
      return undefined;
    }
    const parent = tree.children.get(keyOf(tree.focus.slice(0, -1)));
    return parent?.kind === "ranked" ? parent.mover : undefined;
  });
  /** What is known of the root's children. */
  const rootChildren = $derived(tree?.children.get(keyOf(tree.focus)));

  /** The item with the tab stop, as last set; kept on a shown item by `cursor`. */
  let current = $state<string>();
  const cursor = $derived(
    shown.some((item) => item.id === current) ? current : (shown[0]?.id ?? undefined),
  );

  let panel = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  /** What scrolls the tree; back to its top when the panel's root changes. */
  let scroller = $state<HTMLElement>();
  const rootKey = $derived(tree === undefined ? undefined : keyOf(tree.focus));
  $effect(() => {
    // Read first, so that the effect runs again at each new root. Svelte unsets a bound element
    // to null when it goes.
    if (rootKey !== undefined && scroller instanceof HTMLElement) {
      scroller.scrollTop = 0;
    }
  });

  /** The place of a vertex. */
  function placeOf(vertex: Vertex): Place | undefined {
    return cells[vertex];
  }

  /** A move's cell, by its short name. */
  function nameOf(vertex: Vertex): string {
    const place = placeOf(vertex);
    return place === undefined ? "" : cellName(place);
  }

  /** The accessible name of a move. */
  function labelOf(move: RankedMove, mover: Player): string {
    const place = placeOf(move.vertex);
    const at =
      place === undefined
        ? "a cell"
        : `row ${String(place.row + 1)}, column ${String(place.col + 1)}`;
    return `${playerTitle(mover)} at ${at}: ${scoreWords(move.score)}`;
  }

  /** How wide a picture is whose longer side is `size` rem. */
  function widthFor(size: number): string {
    return `${String(cols >= rows ? size : (size * cols) / rows)}rem`;
  }

  /**
   * Where the keyboard focus is in the panel, and the element that has it: kept from the focus
   * events, so that it is known once that element has gone. Undefined while the focus is elsewhere.
   */
  let spot: { readonly at: Spot; readonly element: HTMLElement } | undefined;
  /** The tree the panel showed last. */
  let before: Tree | undefined;

  function onfocusin(event: FocusEvent): void {
    const target = event.target;
    if (!(target instanceof HTMLElement)) {
      return;
    }
    const id = target.closest<HTMLElement>("[data-id]")?.dataset.id;
    const crumb = Number(target.closest<HTMLElement>("[data-crumb]")?.dataset.crumb);
    const path = crumbs[crumb]?.path;
    if (id !== undefined) {
      spot = { at: { kind: "item", id }, element: target };
    } else if (path !== undefined) {
      spot = { at: { kind: "crumb", path }, element: target };
    } else if (!(spot?.at.kind === "waiting" && target === scroller)) {
      spot = undefined;
    }
  }

  function onfocusout(event: FocusEvent): void {
    // Without a next target, the focus went with its element, or to the page: the effect below
    // tells which.
    if (event.relatedTarget instanceof Node && panel?.contains(event.relatedTarget) === false) {
      spot = undefined;
    }
  }

  // When the tree changes (a command, an answer, a new root), the focus it held in the panel goes
  // where `refocus` says: to the item in the place of the one gone, or the new root's first item.
  $effect(() => {
    const after = tree;
    untrack(() => {
      const last = before;
      before = after;
      if (spot === undefined || last === undefined || after === undefined) {
        return;
      }
      const { at, element } = spot;
      const active = document.activeElement;
      const held =
        panel?.contains(active) === true ||
        (!element.isConnected && (active === null || active === document.body));
      if (!live || !held) {
        spot = undefined;
        return;
      }
      const to = refocus(last, after, at);
      if (to !== undefined) {
        // The item that pointed at a cell may have gone without a blur.
        onhint(undefined);
        void land(to);
      }
    });
  });

  /** Moves the keyboard focus to `to`. */
  async function land(to: NonNullable<ReturnType<typeof refocus>>): Promise<void> {
    switch (to.kind) {
      case "item":
        await focusItem(to.id);
        break;
      case "waiting":
        // Svelte unsets a bound element to null when it goes.
        if (scroller instanceof HTMLElement) {
          spot = { at: to, element: scroller };
          scroller.focus();
        } else {
          spot = undefined;
        }
        break;
    }
  }

  /** Moves the keyboard focus to the item `id`. */
  async function focusItem(id: string): Promise<void> {
    current = id;
    await tick();
    list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.focus();
  }

  function onkeydown(event: KeyboardEvent): void {
    const at = (event.target as Element | null)?.closest<HTMLElement>("[data-id]")?.dataset.id;
    if (at === undefined || event.altKey || event.ctrlKey || event.metaKey) {
      return;
    }
    const action = keyAction(shown, at, event.key);
    if (action === undefined) {
      return;
    }
    event.preventDefault();
    // A command's effect on the focus is `refocus`'s, in the effect above.
    if (action.command !== undefined) {
      onact(action.command);
    }
    if (action.to !== undefined) {
      void focusItem(action.to);
    }
  }

  /** Opens or closes the move at `path`, as a click on it does. */
  function toggle(path: Path, expanded: boolean): void {
    onact({ kind: expanded ? "collapse" : "expand", path });
  }
</script>

{#snippet moves(tree: Tree, path: Path, level: number)}
  {const children = $derived(tree.children.get(keyOf(path)))}
  {#if children?.kind === "ranked"}
    {const listed = $derived(shownMoves(tree, path, children))}
    {#each listed as move, index (move.vertex)}
      {const child = $derived([...path, move.vertex])}
      {const id = $derived(moveId(child))}
      {const openable = $derived(move.next.kind === "toMove")}
      {const expanded = $derived(openable && tree.expanded.has(keyOf(child)))}
      <li
        role="treeitem"
        class="item"
        data-id={id}
        tabindex={id === cursor ? 0 : -1}
        aria-level={level}
        aria-setsize={children.moves.length}
        aria-posinset={index + 1}
        aria-expanded={openable ? expanded : undefined}
        aria-selected={id === cursor}
        aria-label={labelOf(move, children.mover)}
        aria-keyshortcuts={openable ? "F" : undefined}
        onfocus={(event) => {
          if (event.target === event.currentTarget) {
            current = id;
            onhint(move.vertex);
          }
        }}
        onblur={(event) => {
          if (event.target === event.currentTarget) {
            onhint(undefined);
          }
        }}
      >
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="row"
          onpointerenter={() => {
            onhint(move.vertex);
          }}
          onpointerleave={() => {
            onhint(undefined);
          }}
          onclick={() => {
            current = id;
            if (openable) {
              toggle(child, expanded);
            }
          }}
        >
          <span class={["twisty", { open: expanded, none: !openable }]}>
            <Icon name="chevron" />
          </span>
          <Thumbnail
            {rows}
            {cols}
            tiling={tiling.kind}
            {cells}
            contents={move.board.contents}
            placed={move.vertex}
            mover={children.mover}
            width={widthFor(level === 1 ? 5 : 4)}
          />
          <span class="what">
            <span class="cell-name"><Glyph player={children.mover} />{nameOf(move.vertex)}</span>
            <span class={["score", toneOf(move.score)]}>{scoreText(move.score)}</span>
          </span>
          {#if openable}
            <button
              type="button"
              class="zoom"
              tabindex="-1"
              title="Focus"
              aria-hidden="true"
              onclick={(event) => {
                event.stopPropagation();
                onact({ kind: "focus", path: child });
              }}
            >
              <Icon name="zoom" />
            </button>
          {/if}
        </div>
        {#if expanded}
          <ul role="group">
            {@render moves(tree, child, level + 1)}
          </ul>
        {/if}
      </li>
    {/each}
    {#if listed.length < children.moves.length}
      {const id = $derived(moreId(path))}
      <!-- The tree's keydown handles its keys: Enter shows all. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        role="treeitem"
        class="item more"
        data-id={id}
        tabindex={id === cursor ? 0 : -1}
        aria-level={level}
        aria-selected={id === cursor}
        onfocus={() => {
          current = id;
        }}
        onclick={() => {
          current = id;
          onact({ kind: "showAll", path });
        }}
      >
        Show all {children.moves.length}
      </li>
    {/if}
  {:else if children?.kind === "waiting"}
    <li role="none" class="note"><span class="spinner" aria-hidden="true"></span>Analysing…</li>
  {:else if children?.kind === "failed"}
    <li role="none" class="note"><Icon name="warning" />{children.message}</li>
  {/if}
{/snippet}

<aside bind:this={panel} class="analysis" aria-label="Analysis" {onfocusin} {onfocusout}>
  <header class="head">
    <h2>Analysis</h2>
    <p class="assumes" title="The scores are for you, under this end rule">
      <Glyph player={you} /><span class="visually-hidden">Scores for {playerName(you)}, </span>
      {ruleName(rule.kind)}
    </p>
    <button
      type="button"
      class="collapse"
      aria-expanded={open}
      aria-controls="analysis-body"
      title={open ? "Hide analysis" : "Show analysis"}
      aria-label={open ? "Hide analysis" : "Show analysis"}
      onclick={() => {
        open = !open;
      }}
    >
      <span class={["twisty", { open }]}><Icon name="chevron" /></span>
    </button>
  </header>
  <div id="analysis-body" class={["body", { closed: !open, dimmed: !live }]} inert={!live}>
    {#if failure !== undefined}
      <p class="note"><Icon name="warning" />The analysis failed: {failure}</p>
    {/if}
    {#if tree !== undefined}
      {#if tree.focus.length > 0}
        <nav class="trail" aria-label="Breadcrumbs">
          <ol>
            {#each crumbs as crumb, index (keyOf(crumb.path))}
              {const last = $derived(index === crumbs.length - 1)}
              <li>
                <button
                  type="button"
                  class="crumb"
                  data-crumb={index}
                  aria-current={last ? "location" : undefined}
                  onclick={() => {
                    onact({ kind: "focus", path: crumb.path });
                  }}
                >
                  {crumb.move === undefined ? "Now" : nameOf(crumb.move.vertex)}
                </button>
              </li>
            {/each}
          </ol>
        </nav>
        {#if root !== undefined}
          <div class="root">
            <Thumbnail
              {rows}
              {cols}
              tiling={tiling.kind}
              {cells}
              contents={root.board.contents}
              placed={root.vertex}
              mover={rootMover}
              width={widthFor(10)}
            />
            <span class={["score", toneOf(root.score)]}>{scoreText(root.score)}</span>
          </div>
        {/if}
      {/if}
      <div bind:this={scroller} class="scroll" tabindex="-1">
        {#if rootChildren?.kind === "ranked"}
          <ul bind:this={list} class="tree" role="tree" aria-label="Moves" {onkeydown}>
            {@render moves(tree, tree.focus, 1)}
          </ul>
        {:else}
          <ul class="tree" role="none">
            {@render moves(tree, tree.focus, 1)}
          </ul>
        {/if}
      </div>
    {/if}
  </div>
</aside>

<style>
  .analysis {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    padding: 10px 12px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--pill-bg);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  h2 {
    margin: 0;
    font-size: 1rem;
  }

  .assumes {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 0;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .collapse {
    display: none;
    margin-left: auto;
    padding: 4px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: none;
    color: var(--fg);
    cursor: pointer;
  }

  .collapse:hover {
    border-color: var(--cell-border);
  }

  .collapse:focus-visible,
  .crumb:focus-visible,
  .scroll:focus-visible,
  .item:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  /* The trail and the root's picture stay; the tree scrolls below them. */
  .body {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-height: 0;
    transition: opacity 200ms;
  }

  /* Outside the player's turn: the last tree, dimmed; the header stays as it is. */
  .body.dimmed {
    opacity: 0.5;
  }

  .scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
  }

  .trail,
  .root {
    flex: none;
  }

  .trail ol {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
  }

  .trail li + li::before {
    content: "›";
    margin: 0 2px;
    color: var(--muted);
  }

  .crumb {
    padding: 2px 6px;
    border: 1px solid transparent;
    border-radius: 6px;
    background: none;
    color: var(--fg);
    font: inherit;
    font-size: 0.9rem;
    cursor: pointer;
  }

  .crumb:hover {
    border-color: var(--cell-border);
  }

  .crumb[aria-current] {
    font-weight: 600;
  }

  .root {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }

  .root :global(.thumbnail) {
    max-width: 60%;
  }

  .tree,
  .tree :global([role="group"]) {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tree :global([role="group"]) {
    margin-left: 14px;
    padding-left: 6px;
    border-left: 1px solid var(--cell-border);
  }

  .item {
    border-radius: 8px;
  }

  .item:focus {
    outline: none;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 4px;
    border-radius: 8px;
    cursor: pointer;
  }

  .row:hover {
    background: color-mix(in srgb, var(--fg) 6%, transparent);
  }

  .item:focus-visible > .row {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }

  .twisty {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: 1.1rem;
    color: var(--muted);
    transition: transform 150ms;
  }

  .twisty.open {
    transform: rotate(90deg);
  }

  .twisty.none {
    visibility: hidden;
  }

  .what {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .cell-name {
    display: flex;
    align-items: center;
    gap: 3px;
    color: var(--muted);
    font-size: 0.8rem;
  }

  .score {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .score.good {
    color: var(--good);
  }

  .score.bad {
    color: var(--bad);
  }

  .zoom {
    display: inline-grid;
    place-items: center;
    margin-left: auto;
    padding: 4px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    cursor: zoom-in;
    opacity: 0;
  }

  .row:hover .zoom,
  .item:focus-visible > .row .zoom {
    opacity: 1;
  }

  .zoom:hover {
    border-color: var(--cell-border);
    color: var(--fg);
  }

  .more {
    padding: 6px 8px 6px 28px;
    color: var(--muted);
    font-size: 0.9rem;
    cursor: pointer;
  }

  .more:hover {
    color: var(--fg);
    text-decoration: underline;
  }

  .more:focus-visible {
    color: var(--fg);
  }

  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 4px 8px;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .spinner {
    width: 0.8rem;
    height: 0.8rem;
    border: 2px solid var(--cell-border);
    border-top-color: var(--fg);
    border-radius: 50%;
  }

  @media (prefers-reduced-motion: no-preference) {
    .spinner {
      animation: spin 0.8s linear infinite;
    }
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  /* On a narrow screen the panel sits below the board, and can be collapsed. */
  @media (max-width: 47.99rem) {
    .collapse {
      display: inline-grid;
      place-items: center;
    }

    .body.closed {
      display: none;
    }
  }

  /* Touch: no hover, so the focus button is always shown. */
  @media (hover: none) {
    .zoom {
      opacity: 1;
    }
  }
</style>
