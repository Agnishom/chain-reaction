# Analysis mode: design

As decided with the owner on 2026-12-24 ([entry](../../devlog/entries/2026-12-24-analysis-mode.md)).
A way to play against the computer while studying the game tree. The game stays the main focus.

## Decisions

- **The owner:**
  - A new mode: you play against the computer as in *Against the computer*, and on your turn the
    screen is split between the game, which stays the larger part, and a panel with the game
    tree from the current position, which you can explore at your ease.
  - **What a node shows:** each position lists its best few moves, ranked by the search's score,
    each with a small picture of the board it leads to and its score. The other moves are one
    click away.
  - **Depth:** the panel opens two levels deep (your best moves, and under each the computer's
    best replies). Clicking a node expands it one level deeper, computed on demand.
  - **Exploring never changes the game.** You still move by clicking the real board. Hovering or
    focusing a node highlights its cell on the real board.
  - **Zooming in:** *focus* on a node makes it the panel's root, with its board picture shown
    larger and a breadcrumb trail from the current position; a breadcrumb zooms back out. The
    panel resets to the current position after each real move.
- **The lead's calls:**
  - **Start screen:** a third way to play against the computer, *Analyse against the computer*,
    next to *Against the computer*; the same setup controls.
  - **The tree comes from the engine and the AI crate**, through the wasm binding, in the
    computer's Web Worker (or a second worker, so that analysis never delays the computer's
    move). Each node's children are the engine's legal moves from that position; each score is
    the search's value of the child under a fixed node budget, so it is reproducible. "Best few"
    is 5 by default.
  - **Scores** are shown from your point of view: "wins in 2" / "loses in 3" for decided values,
    otherwise a signed number. The panel says which end rule the scores assume, since the
    evaluation is the same under every rule (see `docs/algorithm.md`).
  - **Layout:** on a wide screen the panel is a column beside the board, about a third of the
    width; on a narrow screen it sits below the board and can be collapsed. Keyboard: the tree is
    a WAI-ARIA tree (arrow keys to move, Enter to expand, a key for focus).
  - **During the computer's turn** the panel keeps the last tree, dimmed, and refreshes on your
    turn. The live region does not announce the panel's updates.

## A gamelike look (2026-12-24)

- **The owner:** the first build looked sterile and not gamelike (a file-tree list, chess-style
  labels such as "a9", square-grid thumbnails, bare green "+4" numbers). Chosen direction: **hints
  on the board plus move cards**.
- **What that means:**
  - **On the real board,** the best few moves glow as ghost chips in your colour with rank badges
    1–5, so the analysis happens where you play. Hovering or focusing a card lights its cell; the
    hints never take clicks away from the board, and they hide during the computer's turn and
    during animations.
  - **The panel is a stack of move cards.** Each card is a mini board drawn with the game's real
    chips and glyphs, not a grid of squares; the move's cell pulses. The outcome is a tug-of-war
    bar in the players' colours (a crown for "wins in 2", a broken crown for "loses in 3"). The
    card says what the move does in the game's own words ("captures 5", "sets off 3 explosions",
    "endless!"), next to the cell's name.
  - **Tapping a card** plays its reaction on the mini board; the computer's replies fan out
    beneath it as smaller cards, and expanding goes deeper the same way. *Focus* lifts a card to
    the top with a trail of mini boards back to now.
  - The keyboard tree, the screen-reader names (which may keep the plain wording) and the rest of
    the decisions above stay as they are.
- **Coordinates and a fluid link between board and panel (owner, 2026-12-24):**
  - The analysis names cells ("e3"), so the board shows its coordinates: column letters along
    one edge and row numbers along another, in the board's own quiet style. They are shown in
    analysis mode; elsewhere they stay off. Hexagonal and holed boards use the same names as the
    analysis.
  - The link between board and panel works both ways and feels immediate: hovering or focusing a
    card lights its cell on the board (with its hint), and hovering or focusing a cell on the
    board lights the matching card in the panel and scrolls it into view if needed. Moving
    between them is animated gently, never jumpy, and respects reduced motion.
- **Zooming with the game (owner, 2026-12-24):** when a real move is made, the panel does not
  reload. The card of the move just played zooms up to become the new root, and its replies,
  already computed, stay in place; when the computer answers, its reply card zooms up in turn.
  Only what is missing is computed, and it fills in without clearing what is shown. If the move
  played was not in the tree, the panel cross-fades to the new position instead. With reduced
  motion the change is immediate.

- **Undo (owner, 2026-12-24):** analysis mode allows taking moves back. The lead's calls:
  - An *Undo* button in the toolbar (icon with a tooltip), shown in analysis mode only, and
    Ctrl/Cmd+Z. One undo goes back to your previous turn: your last move and the computer's
    replies after it. It can be repeated back to the start of the game. No redo for now.
  - Undo works while the computer is thinking: its search is cancelled. It is disabled before
    your first move and during animations it would cut short only if they are your own move's
    (the animation is skipped, then the undo happens).
  - The game is rebuilt by replaying the shortened history through the engine, so it is exactly
    the earlier position. The panel zooms back out to that position, reusing the tree it had if
    it still has it.
  - A game that has ended can be undone too, which reopens it.
  - *As built* ([entry](../../devlog/entries/2026-12-24-analysis-undo-built.md)): Undo stays
    enabled during every animation once you have moved (your move's, the computer's, and the
    reaction behind the banner): pressing it skips the animation, then undoes, which is how the
    second call above was read. "Back to the start of the game" was read as back to your first
    turn, since one undo goes back to a turn of yours: when you play second, the computer's
    opening move stays. A screen reader hears each undo ("Took back 2 moves, back to move 4."),
    and Ctrl/Cmd+Z works on non-Latin layouts too (the key where a US layout has Z). The computer's search is cancelled by terminating its worker, as
    leaving a game does, but only while it thinks; the next move starts another. The analyst keeps
    the tree of each position it moved on from, as it was when left, back to the first one shown;
    an undo shows that tree again, its contents marked as from an earlier study (faded) until the
    new study replaces them, with what was expanded kept and the focus back on the position.
- **Playing from the panel (owner, 2026-12-24):** a move can be made by clicking it in the
  panel. The lead's calls: each card for one of *your* moves from the current position (the top
  level only, on your turn) has a *Play* button in your colour (the explosion icon, with a
  tooltip); clicking it makes that move on the real board exactly as a board click would, minus
  the reaction preview, since the card already shows the reaction. Tapping the rest of a card
  still plays its reaction on the mini board and opens its replies. Deeper cards (future moves)
  have no Play button. Keyboard: P on a top-level card.
- **A real tree (owner, 2026-12-24):** the nested list of drop-downs gives way to a drawn tree,
  laid out **left to right in the side panel** (the owner's choice). This replaces the "stack of
  move cards" above; the cards' contents carry over to the tree's nodes.
  - The current position is the root at the left. Your candidate moves branch out to its right,
    stacked vertically; the computer's replies branch further right. Nodes are mini boards drawn
    with the real chips, with the cell's name, what the move does and the outcome bar; branches
    are curved lines in the mover's colour, thicker for better moves.
  - Expanding or focusing a node pans and zooms the view smoothly onto it, with a trail back to
    now; after a real move the played node becomes the root with the same motion. On phones the
    panel below the board scrolls sideways; pinch and drag pan the view, and so do the arrow keys.
  - The keyboard model stays a WAI-ARIA tree over the same nodes (the drawing is its view), so
    screen readers and keys work as before.
- **Saying more about what could happen (owner, 2026-12-24):** in the first build every node was
  ranked by its own search, about two moves deep, so values flipped with whose turn the search
  stopped on (your moves +19, every reply +5) and the coarse evaluation tied many moves. The
  owner chose all four fixes:
  - **One consistent search, with lines.** One search from the current position gives the
    tree's values: a node expanded at ply k is searched to the root's depth minus k, in the full
    window, so a move's value is always its best reply's. Depths step to the next time you are to
    move, so every value is read after the opponents' replies. Each of your candidate moves shows
    its expected line (the moves both sides would play) as far as the search saw, as the long
    branch of the tree; alternatives branch off it.
  - **Think longer, deepen live.** About a second per position instead of a fixed 20,000 nodes,
    deepening step by step and updating the tree after each completed depth, with "looking N
    moves ahead" shown. The values at a given depth are reproducible; only how deep it gets in a
    second depends on the machine. It never delays the computer's own move.
  - **Group ties, show differences.** Moves of equal value collapse into one node ("3 equally
    good moves"), and values are shown relative to the best ("best", "−3 chips"), with decided
    values as "wins in N" / "loses in N".
  - **Show risk.** Each of your moves shows its spread over the opponents' replies, the worst and
    the best outcome, as a range on its outcome bar, so a safe move and a gamble with the same
    value look different.
- **No UI lag (owner, 2026-12-24):** in the first build the whole page took about 700 ms to
  update. Updates must be incremental: a new depth or an expansion changes only the nodes it
  touches (keyed nodes with structural sharing, so unchanged nodes do not re-render); mini boards
  are drawn cheaply (one SVG or canvas per board, not a DOM element per cell); nodes far off view
  are not drawn; no heavy work runs on the main thread. The real board must respond to a click
  within a frame whatever the panel is doing; a test or measurement guards this.

## Analysing a finished game (2026-12-24)

- **The owner:** after a game ends, in any mode (hot-seat, against the computer, online), the
  player can analyse it.
- **The lead's calls:**
  - The game-over banner gets an *Analyse* button (icon with a tooltip) in every mode. It opens
    the finished game in a review: the same screen as analysis mode, with the board, the tree
    panel, coordinates and hints.
  - A move scrubber steps through the game (buttons and ←/→, Home/End): the board shows the
    position before the selected move, with the move actually played marked, and the panel shows
    the analysis of that position for the player who was to move.
  - Each played move is rated against the analysis at the same depth: *best*, or how much it
    gave away ("−5 chips", "missed a win in 3"). A small chart of the advantage over the game sits
    with the scrubber; clicking it jumps to that move.
  - Exploring in the review never changes the record. Online, the review is local: the session
    has ended or is left, and nothing is sent.
  - It reuses the analysis mode's search, worker and panel, so it comes after them.
  - *As built* ([entry](../../devlog/entries/2026-12-24-game-review-built.md)), with these calls
    of the lead:
    - **Leaving and coming back.** Opening the review is a change of mode, so an online session is
      left then (that is how "nothing is sent" holds), and the computer stops. From hot-seat play
      or a game against the computer, a *Back to the game* button returns to the finished game and
      its banner; the review's *New game* starts the same setup in the same mode (and display). An
      online review has neither: Home only.
    - **Positions.** A game of n moves has n + 1 positions: the board before each move, and the
      end. The review opens on the first move. At the end, the panel gives way to a summary: each
      player's moves rated and best, and their three worst moves, each a button that goes to it.
    - **Ratings.** One study per position, for its mover, of the analysis's own second, in a worker
      of its own beside the panel's (so the panel is never delayed), the position selected first
      if it is not yet rated, then the rest in order. A rating shows from the study's first step
      and firms up as it deepens. "The same depth" was read as the same ranking: the move played
      and the best are valued by one search. The words: "best" (or "only move"), "−5 chips",
      "missed a win in 3", "slower win: in 5, not 3", "walked into a loss in 4", "lost sooner: in
      2, not 6"; the best move's cell beside them. A best move has a check mark, not a crown, since
      the panel's crowns mean a win.
    - **The chart.** One column per position, the end included, from the middle. With two players
      it is a tug of war, up for you (the first player in hot-seat play), down for the other, each
      position's value turned to your side; with more players each column is the advantage of the
      player to move, in its colour, since a value is for one player against the rest. A position
      not yet rated is a faint tick. The chart is the review's slider for the keyboard and screen
      readers, its value text the move and its rating in words, which a live region also says.
    - **The board** marks the move played with a dashed ring in its mover's colour and the mover's
      ghost chip; the panel's cards have no Play button.
    - **On a phone** the review has the moves' card (the step buttons, the move and its rating,
      the chart) above the board as well as the panel below it, so the analysis mode's split
      (the panel up to 45% of the height, the board the rest) left a 6 × 6 board 117 px high at
      360 × 740. The board comes first in a review: it keeps at least 30% of the height, the card
      is compact, and the panel gives way down to that, keeping room for its tree (or is
      collapsed, for a larger board); the summary at the end takes what it needs and scrolls.
      The phone layouts proper wait for [phone-layouts](../../devlog/items/phone-layouts.md).
    - **The focus** stays in the review when what held it goes (a step button disabled at either
      end of the game, a summary entry gone with the summary): the chart takes it, since the
      arrows step on there and its value says where the review stands.
