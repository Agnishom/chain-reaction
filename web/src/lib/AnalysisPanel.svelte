<!--
  The analysis panel (docs/design/analysis-mode.md): the game tree from the position on the board,
  drawn left to right. The position is the root at the left; its best moves stand in a column to
  its right, each followed by its expected line, the moves both sides would play, as one straight
  branch; expanding a move shows its other moves branching off. Each card is a mini board with
  what the move does, how it compares with the best there, and the outcome as a tug-of-war bar
  (TreeCard.svelte); branches are curves in the mover's colour, thicker for better moves. Where the
  cards go is tree-layout.ts; which cards there are, and their keys, tree-outline.ts.

  The drawing pans and zooms: drag, the wheel (with Ctrl or a pinch, to zoom), two fingers, the
  arrow keys on the empty canvas, and the zoom buttons. Expanding or focusing a move brings it into
  view, and after a move on the board the node it leads to slides into the root's place: the cards
  are keyed by the moves from the start of the game (a closed run by its first move, the one it
  shows), so a card keeps its element when the tree is re-rooted or a move joins or leaves a run,
  and moves there. A card that goes is removed at once, so that no two cards ever overlap. Only the
  cards near the view are drawn.

  Hovering or focusing a card points at its cell on the real board (`onhint`), in its mover's
  colour (a run of equal moves, at all its cells); a tap focuses the card, so its cell stays
  pointed at while the card keeps the focus, the touch form of the hover. A cell hovered on the
  board lights its card here (`lit`) and brings it into view, a frame later, so that following the
  board never delays its answer to a click. The view stays while the pointer is on the board, and goes back once it has
  left it for a moment. On your turn your moves of the position have a Play button (and P), which
  makes the move as a click on the board does, minus the preview; a run of them plays its first
  move, the search's choice among them. Tapping a card plays its move's reaction on its mini
  board, and shows its other moves (or only its line again). A move previewed on the board lights
  its card as a cell hovered does.

  Under the tree, a strip shows the selected card (the one with the tree's tab stop, the first
  until another is chosen): its cell, or a run's cells, what its outcome bar's tooltip says, and
  its Play and Focus as buttons as large as a tap needs, for a finger, which cannot hover for the
  tooltip and is too large for the card's own small buttons.

  Keyboard: the WAI-ARIA tree pattern over the same cards, with a roving tab stop (`keyAction`).
  When the card with the focus goes, the focus moves to what takes its place (`refocus`), never to
  the page. Outside your turn the panel keeps its last tree, dimmed and inert; its header, with the
  collapse button, stays usable. It is not a live region: its updates are not announced. On a
  narrow screen it can be collapsed.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { cellName, outcomeText, progressText } from "./analysis-text";
  import { type Command, type Hint, type Path, type Tree, keyOf } from "./analysis-tree";
  import type { Progress } from "./analyst.svelte";
  import type { Content, EndRule, MoveReport, Player, Score, Spread, Vertex } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { extent } from "./layout";
  import { type MiniGeometry, type Shape, miniBoard } from "./mini-board";
  import { playerColour, playerName, playerTitle } from "./players";
  import { ruleName } from "./rules-text";
  import { type Motion, timeline } from "./timeline";
  import TreeCard from "./TreeCard.svelte";
  import {
    type Box,
    BOARD_WIDTH,
    GAP,
    ROOT_GAP,
    type Placed,
    type Point,
    type View,
    cardsFor,
    centredOn,
    inView,
    kept,
    layout,
    revealing,
    zoomed,
  } from "./tree-layout";
  import {
    type Item,
    keyAction,
    moveId,
    outline,
    playOf,
    refocus,
    tieId,
    trail,
  } from "./tree-outline";

  let {
    tree,
    base,
    progress,
    failure,
    live,
    you,
    them,
    rule,
    shape,
    now,
    lit,
    canPlay,
    offersPlay = true,
    motion,
    onact,
    onhint,
    onplay,
    rehearse,
  }: {
    /** The tree of the position on the board, if any. */
    tree: Tree | undefined;
    /** The moves from the start of the game to the tree's origin: the cards' keys start with them. */
    base: readonly Vertex[];
    /** How far the study of that position has got. */
    progress: Progress | undefined;
    /** Why the analysis failed, if it did. */
    failure: string | undefined;
    /** Whether the tree is of the position on the board, you to move: otherwise dimmed. */
    live: boolean;
    /** The player whose point of view the outcomes take. */
    you: Player;
    /** The only other player, if there is one. */
    them: Player | undefined;
    /** The end rule the scores assume. */
    rule: EndRule;
    /** The board's shape. */
    shape: Shape;
    /** What the board holds at the tree's origin, for the root. */
    now: readonly Content[];
    /** The cell pointed at on the board, or of the move previewed there, if any: its card is lit. */
    lit: Vertex | undefined;
    /** Whether you can make a move from here: it is your turn, and nothing is being played. */
    canPlay: boolean;
    /**
     * Whether the cards offer Play buttons at all: not in the review of a finished game, where
     * nothing is played.
     */
    offersPlay?: boolean;
    /** How to animate: with reduced motion, the view jumps and reactions are not played. */
    motion: Motion;
    /** Does a command to the tree. */
    onact: (command: Command) => void;
    /** Points at the cells of a move (or a run) on the board, or at none. */
    onhint: (hint: Hint | undefined) => void;
    /** Makes the move at `vertex` on the board. */
    onplay: (vertex: Vertex) => void;
    /** What the move at the end of `path`, from the position on the board, does, if known. */
    rehearse: (path: Path) => MoveReport | undefined;
  } = $props();

  /** Whether the panel is open: it can be collapsed on a narrow screen only. */
  let open = $state(true);

  const items = $derived(tree === undefined ? [] : outline(tree));
  /** The cards' sizes, for the board's proportions. */
  const cardSizes = $derived.by(() => {
    const { x, y } = extent(shape.rows, shape.cols, shape.tiling);
    return cardsFor(x, y);
  });
  const drawing = $derived(layout(items, cardSizes));
  const crumbs = $derived(tree === undefined ? [] : trail(tree));
  /** The trail's list, which scrolls sideways where the pointer is coarse. */
  let trailList = $state<HTMLElement>();
  const byId = $derived(new Map(drawing.placed.map((placed) => [placed.item.id, placed])));

  /** The canvas, and its size. */
  let canvas = $state<HTMLElement>();
  let size = $state.raw<Point>({ x: 0, y: 0 });
  /** How the drawing is shown, and whether a change of it is animated (not while dragging). */
  let view = $state.raw<View>({ x: 12, y: 12, scale: 1 });
  let gliding = $state(false);

  /**
   * The view of the root at the top left, at `scale`: by default, `fitting()`.
   */
  function home(scale = fitting()): View {
    return { x: 12, y: 12, scale };
  }

  /**
   * The scale that fits the root, its moves and a glimpse of the replies in the canvas (the rest
   * is a pan away), within limits that keep the cards legible.
   */
  function fitting(): number {
    const wanted = cardSizes.root.width + ROOT_GAP + 1.4 * cardSizes.card.width + GAP.x + 24;
    return size.x > 0 ? Math.min(1, Math.max(0.8, size.x / wanted)) : 1;
  }

  // Once the canvas is first measured, the view fits it.
  let measured = false;
  $effect(() => {
    if (size.x > 0 && !measured) {
      measured = true;
      untrack(() => {
        look(home(), true);
      });
    }
  });

  /**
   * The view before a cell hovered on the board brought its card into view, to go back to once
   * the pointer leaves the board; forgotten once the view changes otherwise.
   */
  let peekFrom: View | undefined;

  /**
   * Changes the view, animated unless `jump` (a drag, a pinch) or with reduced motion; kept on
   * the drawing once the canvas is measured. A `peek` is a look from the board, undone after.
   */
  function look(next: View, jump = false, peek = false): void {
    if (!peek) {
      peekFrom = undefined;
    }
    gliding = !jump && motion === "full";
    view = size.x > 0 && size.y > 0 ? kept(next, drawing.bounds, size) : next;
  }

  $effect(() => {
    if (!(canvas instanceof HTMLElement)) {
      return;
    }
    const observed = canvas;
    const observer = new ResizeObserver(() => {
      size = { x: observed.clientWidth, y: observed.clientHeight };
    });
    observer.observe(observed);
    return () => {
      observer.disconnect();
    };
  });

  /**
   * The card's key: the moves from the start of the game, so that it is kept when re-rooted. A
   * closed run is keyed as its first move, which it shows, so that a move that comes to lead a run,
   * or a run that comes down to one move, keeps its card; an open run's header by its first move.
   */
  function keyOfItem(item: Item): string {
    const at = keyOf([...base, ...item.path]);
    switch (item.kind) {
      case "move":
        return `n:${at}`;
      case "tie": {
        const first = item.moves[0]?.vertex;
        const led = keyOf([...base, ...item.path, ...(first === undefined ? [] : [first])]);
        return item.open ? `t:${led}` : `n:${led}`;
      }
      case "more":
        return `a:${at}`;
    }
  }

  /** The item with the tab stop, as last set; kept on a shown item by `cursor`. */
  let current = $state<string>();
  const cursor = $derived(
    current !== undefined && byId.has(current) ? current : (items[0]?.id ?? undefined),
  );

  /** The cards near the view (and the one with the tab stop), which alone are drawn. */
  const MARGIN = 200;
  const visible = $derived(
    drawing.placed.filter(
      (placed) => placed.item.id === cursor || inView(placed.box, view, size, MARGIN),
    ),
  );
  const visibleIds = $derived(new Set(visible.map((placed) => placed.item.id)));
  /** The branches to the cards drawn, keyed as their cards. */
  const branches = $derived(
    drawing.branches.flatMap((branch) => {
      const placed = byId.get(branch.id);
      return placed !== undefined && visibleIds.has(branch.id)
        ? [{ branch, key: keyOfItem(placed.item) }]
        : [];
    }),
  );

  /**
   * The cell pointed at on the board, as the panel follows it: once the browser has drawn the
   * frame after it changed, so that lighting a card or moving the view never runs in the board's
   * answer to a click (which unsets `lit`, as the turn passes).
   */
  let pointing = $state<Vertex | undefined>(untrack(() => lit));
  $effect(() => {
    const now = lit;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const frame = requestAnimationFrame(() => {
      timer = setTimeout(() => {
        pointing = now;
      }, 0);
    });
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
  });

  /** The card lit from the board: the move of the position at that cell, or its run. */
  const litId = $derived.by(() => {
    if (pointing === undefined) {
      return undefined;
    }
    const direct = moveId([pointing]);
    if (byId.has(direct)) {
      return direct;
    }
    return drawing.placed.find(
      ({ item }) =>
        item.kind === "tie" &&
        item.path.length === 0 &&
        item.moves.some((move) => move.vertex === pointing),
    )?.item.id;
  });

  /** The card hovered or focused, whose cells are pointed at on the board: a move's, or a run's. */
  function hintOf(item: Item | undefined): Hint | undefined {
    switch (item?.kind) {
      case undefined:
      case "more":
        return undefined;
      case "move":
        return { vertices: [item.move.vertex], mover: item.mover };
      case "tie":
        return { vertices: item.moves.map((move) => move.vertex), mover: item.mover };
    }
  }

  /** The box around a card and the column of its moves, which expanding it brings into view. */
  function withMoves(box: Box): Box {
    return { ...box, width: box.width + GAP.x + cardSizes.card.width };
  }

  /** How long the pointer must have left the board before the view goes back, in milliseconds. */
  const RETURN_MS = 350;
  /** The view's going back, once the pointer has left the board, if it is due. */
  let returning: ReturnType<typeof setTimeout> | undefined;

  // A cell hovered on the board brings its card into view, if it is out of it. The view stays
  // there while the pointer is on the board (over a gap, or a cell with no card, it does not
  // move), and goes back to where it was once the pointer has left the board for a moment.
  $effect(() => {
    const id = litId;
    const at = pointing;
    untrack(() => {
      clearTimeout(returning);
      returning = undefined;
      const placed = id === undefined ? undefined : byId.get(id);
      if (placed !== undefined) {
        const from = peekFrom ?? view;
        const next = revealing(view, placed.box, size);
        if (next !== view) {
          look(next, false, true);
          peekFrom = from;
        }
      } else if (at === undefined && peekFrom !== undefined) {
        returning = setTimeout(() => {
          returning = undefined;
          if (peekFrom !== undefined) {
            look(peekFrom, false, true);
            peekFrom = undefined;
          }
        }, RETURN_MS);
      }
    });
    return () => {
      clearTimeout(returning);
    };
  });

  // After a move on the board, the tree is re-rooted: the view goes back to the root, the cards
  // sliding to their new places. A new tree (another game, another position) starts there too.
  let shownBase: string | undefined;
  $effect(() => {
    const at = keyOf(base);
    untrack(() => {
      if (at !== shownBase) {
        shownBase = at;
        look(home());
      }
    });
  });

  // A trail that scrolls (one row of finger-sized crumbs) shows its end: the focus.
  $effect(() => {
    if (trailList !== undefined && crumbs.length > 0) {
      trailList.scrollLeft = trailList.scrollWidth;
    }
  });

  // Focusing a node brings it to the left of the middle, its moves to its right.
  let shownFocus: string | undefined;
  $effect(() => {
    const focus = tree === undefined ? undefined : keyOf(tree.focus);
    const target = tree === undefined ? undefined : byId.get(moveId(tree.focus));
    untrack(() => {
      if (focus === shownFocus) {
        return;
      }
      if (focus === "" || focus === undefined) {
        shownFocus = focus;
        look(home());
      } else if (target !== undefined) {
        shownFocus = focus;
        look(centredOn(target.box, size, view.scale, { x: 0.35, y: 0.4 }));
      }
    });
  });

  /** A card to bring into view once it is drawn, with its moves if `withMoves`. */
  let following: { readonly id: string; readonly moves: boolean } | undefined;
  $effect(() => {
    const target = following === undefined ? undefined : byId.get(following.id);
    untrack(() => {
      if (target !== undefined && following !== undefined) {
        look(revealing(view, following.moves ? withMoves(target.box) : target.box, size));
        following = undefined;
      }
    });
  });

  /** Does `command`, bringing what it opens into view. */
  function act(command: Command): void {
    switch (command.kind) {
      case "expand":
      case "showAll":
        following = { id: moveId(command.path), moves: true };
        break;
      case "openTie":
        following = { id: tieId(command.path, command.tie), moves: false };
        break;
      case "collapse":
      case "closeTie":
      case "focus":
        break;
    }
    onact(command);
  }

  /** The reaction being played on a card's mini board, if any. */
  let reacting = $state.raw<{ readonly id: string; readonly geometry: MiniGeometry }>();
  let reaction = new AbortController();

  /** Plays the reaction of the move of `item` on its mini board, with full motion only. */
  async function react(item: Extract<Item, { kind: "move" }>): Promise<void> {
    reaction.abort();
    reaction = new AbortController();
    const { signal } = reaction;
    reacting = undefined;
    const report = motion === "full" ? rehearse(item.path) : undefined;
    if (report === undefined || report.waves.length === 0) {
      return;
    }
    const { steps } = timeline(report, "full");
    for (const step of steps) {
      if (signal.aborted) {
        return;
      }
      reacting = {
        id: item.id,
        geometry: miniBoard(shape, step.frame.contents, report.vertex, step.frame.fired),
      };
      await new Promise((resolve) => setTimeout(resolve, Math.min(step.duration, 260)));
    }
    if (!signal.aborted) {
      reacting = undefined;
    }
  }

  /** The item of a card element, from its `data-id`. */
  function itemAt(target: EventTarget | null): Item | undefined {
    const id =
      target instanceof Element ? target.closest<HTMLElement>("[data-id]")?.dataset.id : undefined;
    return id === undefined ? undefined : byId.get(id)?.item;
  }

  /**
   * `live`, as the panel shows it: once the browser has drawn the frame after a change, so that
   * dimming the whole panel never delays the board's answer to a click. What can be done from the
   * panel follows `live` itself.
   */
  let awake = $state(untrack(() => live));
  $effect(() => {
    const now = live;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const frame = requestAnimationFrame(() => {
      timer = setTimeout(() => {
        awake = now;
      }, 0);
    });
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
  });

  /**
   * Whether the move of `item` is one you could play from here: yours, from the position; or a
   * closed run of those, which plays its first move (`playOf`).
   */
  function candidate(item: Item): boolean {
    switch (item.kind) {
      case "move":
        return item.path.length === 1 && item.mover === you;
      case "tie":
        return !item.open && item.path.length === 0 && item.mover === you;
      case "more":
        return false;
    }
  }

  /** Makes the move that `item` plays, if it can be played now. */
  function playItem(item: Item): void {
    const vertex = playable(item) ? playOf(item)?.[0] : undefined;
    if (vertex !== undefined) {
      onplay(vertex);
    }
  }

  /**
   * Whether `item` can be played now: a candidate, on your turn. Its card shows its Play button
   * whether or not: the dimmed panel hides it outside your turn, so that a turn changing does not
   * draw every card again.
   */
  function playable(item: Item): boolean {
    return canPlay && live && candidate(item);
  }

  /** What a click on a card does: plays, focuses, or opens and closes it. */
  function onclick(event: MouseEvent): void {
    if (dragged) {
      return;
    }
    const item = itemAt(event.target);
    if (item === undefined) {
      return;
    }
    current = item.id;
    const action =
      event.target instanceof Element
        ? event.target.closest<HTMLElement>("[data-action]")?.dataset.action
        : undefined;
    switch (item.kind) {
      case "move":
        if (action === "play" && playable(item)) {
          playItem(item);
        } else if (action === "focus") {
          act({ kind: "focus", path: item.path });
        } else {
          void react(item);
          if (item.openable) {
            act({ kind: item.mode === "expanded" ? "collapse" : "expand", path: item.path });
          }
        }
        break;
      case "tie":
        if (action === "play" && playable(item)) {
          playItem(item);
        } else {
          act({ kind: item.open ? "closeTie" : "openTie", path: item.path, tie: item.tie });
        }
        break;
      case "more":
        act({ kind: "showAll", path: item.path });
        break;
    }
  }

  function onpointerover(event: PointerEvent): void {
    onhint(hintOf(itemAt(event.target)));
  }

  function onpointerout(event: PointerEvent): void {
    if (itemAt(event.relatedTarget) === undefined) {
      onhint(undefined);
    }
  }

  // Panning and zooming by pointer: one pointer drags, two pinch.
  // Not shown: the pointers down only steer the view.
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const pointers = new Map<number, Point>();
  /** Whether the pointer moved enough to be a drag, so that its click does nothing. */
  let dragged = false;
  let pressed: Point | undefined;

  function onpointerdown(event: PointerEvent): void {
    if (event.button !== 0 || !(canvas instanceof HTMLElement)) {
      return;
    }
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    pressed = { x: event.clientX, y: event.clientY };
    dragged = false;
  }

  function onpointermove(event: PointerEvent): void {
    const last = pointers.get(event.pointerId);
    if (last === undefined || !(canvas instanceof HTMLElement)) {
      return;
    }
    const at = { x: event.clientX, y: event.clientY };
    if (!dragged && pressed !== undefined && Math.hypot(at.x - pressed.x, at.y - pressed.y) > 6) {
      dragged = true;
      canvas.setPointerCapture(event.pointerId);
    }
    if (!dragged) {
      return;
    }
    if (pointers.size === 2) {
      const other = [...pointers].find(([id]) => id !== event.pointerId)?.[1];
      if (other !== undefined) {
        const before = Math.hypot(last.x - other.x, last.y - other.y);
        const after = Math.hypot(at.x - other.x, at.y - other.y);
        const rect = canvas.getBoundingClientRect();
        const middle = { x: (at.x + other.x) / 2 - rect.left, y: (at.y + other.y) / 2 - rect.top };
        look(zoomed(view, before > 0 ? after / before : 1, middle), true);
      }
    } else {
      look({ ...view, x: view.x + at.x - last.x, y: view.y + at.y - last.y }, true);
    }
    pointers.set(event.pointerId, at);
  }

  function onpointerup(event: PointerEvent): void {
    pointers.delete(event.pointerId);
    if (pointers.size === 0) {
      // The click that ends a drag comes after this: it is ignored, then forgotten.
      setTimeout(() => {
        dragged = false;
      }, 0);
    }
  }

  function onwheel(event: WheelEvent): void {
    if (!(canvas instanceof HTMLElement)) {
      return;
    }
    event.preventDefault();
    if (event.ctrlKey || event.metaKey) {
      const rect = canvas.getBoundingClientRect();
      const at = { x: event.clientX - rect.left, y: event.clientY - rect.top };
      look(zoomed(view, Math.exp(-event.deltaY / 200), at), true);
    } else {
      look({ ...view, x: view.x - event.deltaX, y: view.y - event.deltaY }, true);
    }
  }

  /** Zooms about the middle of the canvas. */
  function zoomBy(factor: number): void {
    look(zoomed(view, factor, { x: size.x / 2, y: size.y / 2 }));
  }

  /**
   * Where the keyboard focus is in the tree: the item that had it, kept from the focus events so
   * that it is known once its element has gone; `waiting` while there is no item yet.
   */
  let spot: { readonly id: string | undefined; readonly element: HTMLElement } | undefined;
  /** The items shown last, and the position they were of. */
  let before: { readonly items: readonly Item[]; readonly position: number | undefined } = {
    items: [],
    position: undefined,
  };

  function onfocusin(event: FocusEvent): void {
    const target = event.target;
    if (!(target instanceof HTMLElement)) {
      return;
    }
    const item = itemAt(target);
    if (item !== undefined && target.dataset.id === item.id) {
      spot = { id: item.id, element: target };
      current = item.id;
      onhint(hintOf(item));
      const placed = byId.get(item.id);
      if (placed !== undefined) {
        look(revealing(view, placed.box, size));
      }
    } else if (target === canvas && spot?.id === undefined && spot !== undefined) {
      // Waiting for the first item.
    } else {
      spot = undefined;
    }
  }

  function onfocusout(event: FocusEvent): void {
    if (itemAt(event.relatedTarget) === undefined) {
      onhint(undefined);
    }
    if (event.relatedTarget instanceof Node && canvas?.contains(event.relatedTarget) === false) {
      spot = undefined;
    }
  }

  // When the items change (a command, an answer, a move on the board), the focus they held goes
  // where `refocus` says: to the item in the place of the one gone, or the first item.
  $effect(() => {
    const after = items;
    const position = tree?.position;
    untrack(() => {
      const last = before;
      before = { items: after, position };
      if (spot === undefined) {
        return;
      }
      const { id, element } = spot;
      const active = document.activeElement;
      const held =
        canvas?.contains(active) === true ||
        (!element.isConnected && (active === null || active === document.body));
      if (!live || !held) {
        spot = undefined;
        return;
      }
      const to = refocus(last.items, after, last.position === position, id);
      if (to === undefined) {
        // The item stays, but its card may have been drawn anew (a run opened or closed): the
        // focus follows it to its new element.
        if (id !== undefined && !element.isConnected) {
          void focusItem(id);
        }
        return;
      }
      onhint(undefined);
      switch (to.kind) {
        case "item":
          void focusItem(to.id);
          break;
        case "waiting":
          if (canvas instanceof HTMLElement) {
            spot = { id: undefined, element: canvas };
            canvas.focus();
          }
          break;
      }
    });
  });

  /** Moves the keyboard focus to the item `id`, brought into view first. */
  async function focusItem(id: string): Promise<void> {
    current = id;
    const placed = byId.get(id);
    if (placed !== undefined) {
      look(revealing(view, placed.box, size));
    }
    await tick();
    canvas?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.focus();
  }

  /** How far an arrow key pans the canvas, in pixels. */
  const STEP = 60;

  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey) {
      return;
    }
    if (event.key === "+" || event.key === "=" || event.key === "-") {
      event.preventDefault();
      zoomBy(event.key === "-" ? 1 / 1.25 : 1.25);
      return;
    }
    const at = itemAt(event.target);
    if (at === undefined) {
      // The empty canvas: the arrows pan.
      const pan: Partial<Record<string, Point>> = {
        ArrowLeft: { x: STEP, y: 0 },
        ArrowRight: { x: -STEP, y: 0 },
        ArrowUp: { x: 0, y: STEP },
        ArrowDown: { x: 0, y: -STEP },
      };
      const by = pan[event.key];
      if (by !== undefined && event.target === canvas) {
        event.preventDefault();
        look({ ...view, x: view.x + by.x, y: view.y + by.y });
      }
      return;
    }
    const action = keyAction(items, at.id, event.key);
    if (action === undefined) {
      return;
    }
    event.preventDefault();
    const command = action.command;
    if (command !== undefined) {
      switch (command.kind) {
        case "tree":
          act(command.command);
          break;
        case "play":
          playItem(at);
          break;
      }
    }
    if (action.to !== undefined) {
      void focusItem(action.to);
    }
  }

  /** The card selected, with the tree's tab stop: the strip under the tree shows it. */
  const selected = $derived(cursor === undefined ? undefined : byId.get(cursor)?.item);

  /** What the strip shows of a card: a move's or a run's, not a "show all". */
  interface Strip {
    readonly mover: Player;
    /** Its cell's name, or its run's cells'. */
    readonly name: string;
    /** Whether it is a run's. */
    readonly run: boolean;
    readonly score: Score;
    readonly spread: Spread;
    /** The move its Play makes, if it offers one (see `candidate`). */
    readonly play: Vertex | undefined;
    /** Whether it offers Focus, as its card does. */
    readonly focus: boolean;
  }

  /** What the strip shows of `item`, if anything. */
  function stripOf(item: Item | undefined): Strip | undefined {
    switch (item?.kind) {
      case undefined:
      case "more":
        return undefined;
      case "move":
        return {
          mover: item.mover,
          name: nameOf(item.move.vertex),
          run: false,
          score: item.move.score,
          spread: item.move.spread,
          play: offersPlay && candidate(item) ? item.move.vertex : undefined,
          focus: item.openable,
        };
      case "tie": {
        const first = item.moves[0];
        return first === undefined
          ? undefined
          : {
              mover: item.mover,
              name: item.moves.map((move) => nameOf(move.vertex)).join(" "),
              run: true,
              score: first.score,
              spread: first.spread,
              play: offersPlay && candidate(item) ? first.vertex : undefined,
              focus: false,
            };
      }
    }
  }

  const strip = $derived(stripOf(selected));

  /** The key of the root's card: the moves to the position, as a move's card would have. */
  const rootKey = $derived(`n:${keyOf(base)}`);

  /** The cards drawn, the root first. */
  const cards = $derived<
    readonly { readonly key: string; readonly placed: Placed | undefined; readonly box: Box }[]
  >([
    { key: rootKey, placed: undefined, box: drawing.root },
    ...visible.map((placed) => ({ key: keyOfItem(placed.item), placed, box: placed.box })),
  ]);

  /** The colour of the player who made the last move of `path`, if any. */
  function crumbMover(path: Path): string | undefined {
    const parent = tree?.children.get(keyOf(path.slice(0, -1)));
    return path.length > 0 && parent?.kind === "ranked" ? playerColour(parent.mover) : undefined;
  }

  /** A move's name: its cell. */
  function nameOf(vertex: Vertex): string {
    const place = shape.cells[vertex];
    return place === undefined ? "" : cellName(place);
  }

  /** Where a cell is, in words. */
  function placeOf(vertex: Vertex): string {
    const place = shape.cells[vertex];
    return place === undefined
      ? "a cell"
      : `${cellName(place)}, row ${String(place.row + 1)}, column ${String(place.col + 1)}`;
  }
</script>

<aside class={["analysis", { open }]} aria-label="Analysis">
  <header class="head">
    <h2>Analysis</h2>
    <p class="assumes">
      <Glyph player={you} /><span aria-hidden="true">for you ·</span><span class="visually-hidden">
        Outcomes for {playerName(you)},
      </span>
      {ruleName(rule.kind)}
    </p>
    {#if progress !== undefined}
      <p class="assumes progress">
        {#if progress.thinking}<span class="spinner" aria-hidden="true"></span>{/if}
        {progressText(progress.plies)}
      </p>
    {/if}
    <button
      type="button"
      class="collapse tap-area"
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
  <div id="analysis-body" class={["body", { closed: !open, dimmed: !awake }]} inert={!awake}>
    {#if failure !== undefined}
      <p class="note"><Icon name="warning" />The analysis failed: {failure}</p>
    {/if}
    {#if tree !== undefined && tree.focus.length > 0}
      <nav class="trail" aria-label="Back to now">
        <ol bind:this={trailList}>
          {#each crumbs as crumb, index (keyOf(crumb.path))}
            {const last = $derived(index === crumbs.length - 1)}
            <li>
              <button
                type="button"
                class="crumb"
                aria-current={last ? "location" : undefined}
                style:--mover={crumbMover(crumb.path)}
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
    {/if}
    <!-- The tree and its strip share the least height the tree alone had. -->
    <div class="area">
      <!-- The zoom buttons and the notes stand beside the tree, which holds only its items. -->
      <div class="stage">
        <!-- The tree's keydown handles its keys; the canvas takes the arrows when it has the focus. -->
        <div
          bind:this={canvas}
          class="canvas"
          role="tree"
          aria-label="Moves"
          tabindex="-1"
          {onkeydown}
          {onclick}
          {onpointerover}
          {onpointerout}
          {onpointerdown}
          {onpointermove}
          {onpointerup}
          onpointercancel={onpointerup}
          {onwheel}
          {onfocusin}
          {onfocusout}
        >
          <div
            class={["world", { gliding }]}
            style:--board-width="{String(BOARD_WIDTH)}px"
            style:transform="translate({String(view.x)}px, {String(view.y)}px) scale({String(
              view.scale,
            )})"
            ontransitionend={() => {
              gliding = false;
            }}
          >
            <svg
              class="branches"
              width={drawing.bounds.width}
              height={drawing.bounds.height}
              aria-hidden="true"
            >
              {#each branches as { branch, key } (key)}
                <path
                  d={branch.d}
                  style:d="path('{branch.d}')"
                  stroke-width={branch.width}
                  style:stroke={playerColour(branch.mover)}
                />
              {/each}
            </svg>
            {#each cards as card (card.key)}
              <div
                class="slot"
                style:transform="translate({String(card.box.x)}px, {String(card.box.y)}px)"
                style:width="{String(card.box.width)}px"
                style:height="{String(card.box.height)}px"
              >
                <TreeCard
                  item={card.placed?.item}
                  {shape}
                  {now}
                  {you}
                  {them}
                  {nameOf}
                  {placeOf}
                  tabbable={card.placed !== undefined && card.placed.item.id === cursor}
                  lit={card.placed !== undefined && card.placed.item.id === litId}
                  playable={offersPlay && card.placed !== undefined && candidate(card.placed.item)}
                  reacting={card.placed !== undefined && reacting?.id === card.placed.item.id
                    ? reacting.geometry
                    : undefined}
                />
              </div>
            {/each}
          </div>
        </div>
        {#if tree !== undefined && items.length === 0}
          {const root = $derived(tree.children.get(keyOf([])))}
          <p class="note waiting">
            {#if root?.kind === "failed"}
              <Icon name="warning" />{root.message}
            {:else if live}
              <!-- Only a position you are to move in is studied: not the computer's, nor the end. -->
              <span class="spinner" aria-hidden="true"></span>Analysing…
            {/if}
          </p>
        {/if}
        <div class="zoom">
          <button
            type="button"
            title="Zoom out"
            aria-label="Zoom out"
            aria-keyshortcuts="-"
            onclick={() => {
              zoomBy(1 / 1.25);
            }}
          >
            <Icon name="minus" />
          </button>
          <button
            type="button"
            title="Zoom in"
            aria-label="Zoom in"
            aria-keyshortcuts="+"
            onclick={() => {
              zoomBy(1.25);
            }}
          >
            <Icon name="plus" />
          </button>
        </div>
      </div>
      {#if strip !== undefined && selected !== undefined}
        <div class="strip" style:--mover={playerColour(strip.mover)}>
          <p class="facts">
            <span class={["what", { run: strip.run }]}>
              <!-- The glyph and the colour say whose move it is; this says it to a screen reader. -->
              <Glyph player={strip.mover} /><span class="visually-hidden">
                {`${playerTitle(strip.mover)} at `}
              </span>{strip.name}
            </span>
            {outcomeText(strip.score, strip.spread)}
          </p>
          {#if strip.play !== undefined || strip.focus}
            <div class="actions">
              {#if strip.play !== undefined}
                <!-- Hidden outside your turn, as the cards' Play buttons are (see .dimmed). -->
                <button
                  type="button"
                  class="act play"
                  onclick={() => {
                    playItem(selected);
                  }}
                >
                  Play {nameOf(strip.play)}
                </button>
              {/if}
              {#if strip.focus}
                <button
                  type="button"
                  class="act"
                  onclick={() => {
                    act({ kind: "focus", path: selected.path });
                  }}
                >
                  Focus
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>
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
    border-radius: 16px;
    background: var(--pill-bg);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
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

  .progress {
    font-variant-numeric: tabular-nums;
  }

  /* Small, so that the header keeps its height in a phone's short panel; it takes the tap in an
     area of --tap around it (`tap-area`, app.css) [ref:tap-size]. */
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
  .zoom button:focus-visible,
  .canvas:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  .twisty {
    display: inline-grid;
    place-items: center;
    color: var(--muted);
    transition: transform 150ms;
  }

  .twisty.open {
    transform: rotate(90deg);
  }

  .body {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    transition: opacity 200ms;
  }

  /* Outside your turn: the last tree, dimmed; the header stays as it is. */
  .body.dimmed {
    opacity: 0.5;
  }

  /* Nothing can be played outside your turn. */
  .body.dimmed :global(.play) {
    visibility: hidden;
  }

  .trail ol {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .trail li + li::before {
    content: "›";
    margin: 0 2px;
    color: var(--muted);
  }

  .crumb {
    padding: 2px 8px;
    border: 1px solid var(--cell-border);
    border-left: 3px solid var(--mover, var(--fg));
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
  }

  .crumb:hover {
    border-color: var(--fg);
  }

  .crumb[aria-current] {
    font-weight: 700;
  }

  /* Tapped with a finger, a crumb is as wide and tall as a tap needs [ref:tap-size], and the
     trail stays one row, scrolling sideways, so that it takes no more of a phone's short panel
     at any depth. The padding keeps the focus ring inside what the scrolling clips; the margin
     takes it back. */
  @media (pointer: coarse) {
    .trail ol {
      flex-wrap: nowrap;
      margin: -4px;
      padding: 4px;
      overflow-x: auto;
      overscroll-behavior-x: contain;
    }

    .trail li {
      flex: none;
    }

    .crumb {
      min-width: var(--tap);
      min-height: var(--tap);
    }
  }

  /* The tree and the strip under it: at least as high as the tree alone was, the strip taking
     its share from the tree, so that the strip makes the panel no taller where it is short (a
     phone's review). */
  .area {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: 6px;
    min-height: 12rem;
  }

  /* The canvas, with the zoom buttons and notes over it. */
  .stage {
    position: relative;
    display: flex;
    flex: 1 1 auto;
    min-height: 0;
  }

  /* The selected card's facts and actions, in its mover's colour, as the trail's crumbs. */
  .strip {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    padding: 4px 4px 4px 10px;
    border: 1px solid var(--cell-border);
    border-left: 3px solid var(--mover);
    border-radius: 12px;
    background: var(--cell-bg);
  }

  /* A move's cell, then its outcome, in one paragraph. */
  .facts {
    flex: 1 1 6rem;
    min-width: 0;
    margin: 0;
    font-size: 0.8rem;
    line-height: 1.25;
  }

  .what {
    margin-right: 4px;
    font-weight: 700;
  }

  .what :global(.glyph) {
    margin-right: 3px;
  }

  /* A run's cells, on lines of their own: two at most, which scroll. */
  .what.run {
    display: block;
    max-height: 2lh;
    margin-right: 0;
    overflow-y: auto;
  }

  .actions {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }

  /* As wide and tall as a tap needs [ref:tap-size]. */
  .act {
    min-width: var(--tap);
    min-height: var(--tap);
    padding: 0 12px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    font-size: 0.85rem;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    touch-action: manipulation;
  }

  /* Tinted, not filled, so that its words stay legible on every player's colour and theme. */
  .act.play {
    border: 2px solid var(--mover);
    background: color-mix(in srgb, var(--mover) 14%, var(--cell-bg));
  }

  .act:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  @media (hover: hover) {
    .act:hover {
      border-color: var(--fg);
    }
  }

  /* The canvas: the drawing pans and zooms in it; it clips what is outside. */
  .canvas {
    position: relative;
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    border-radius: 12px;
    background:
      radial-gradient(circle, color-mix(in srgb, var(--fg) 9%, transparent) 1px, transparent 1.5px)
        0 0 / 18px 18px,
      var(--bg);
    touch-action: none;
    cursor: grab;
  }

  .canvas:focus {
    outline: none;
  }

  .world {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
  }

  @media (prefers-reduced-motion: no-preference) {
    .world.gliding {
      transition: transform 450ms cubic-bezier(0.2, 0.7, 0.2, 1);
    }

    .branches path {
      transition: d 420ms cubic-bezier(0.2, 0.7, 0.2, 1);
    }
  }

  .branches {
    position: absolute;
    top: 0;
    left: 0;
    overflow: visible;
    pointer-events: none;
  }

  .branches path {
    fill: none;
    stroke-linecap: round;
    opacity: 0.75;
  }

  /* Where a card is drawn; it slides to its new place when the tree changes. */
  .slot {
    position: absolute;
    top: 0;
    left: 0;
  }

  @media (prefers-reduced-motion: no-preference) {
    .slot {
      transition:
        transform 420ms cubic-bezier(0.2, 0.7, 0.2, 1),
        width 420ms cubic-bezier(0.2, 0.7, 0.2, 1),
        height 420ms cubic-bezier(0.2, 0.7, 0.2, 1);
    }
  }

  .zoom {
    position: absolute;
    right: 8px;
    bottom: 8px;
    display: flex;
    gap: 4px;
  }

  /* As wide and tall as a tap needs [ref:tap-size]. */
  .zoom button {
    display: inline-grid;
    place-items: center;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 50%;
    background: var(--cell-bg);
    color: var(--fg);
    box-shadow: 0 1px 3px var(--shadow);
    cursor: pointer;
  }

  .zoom button:hover {
    border-color: var(--fg);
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

  .waiting {
    position: absolute;
    top: 112px;
    left: 12px;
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
</style>
