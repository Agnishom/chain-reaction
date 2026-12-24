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
    "endless!"), with no coordinates.
  - **Tapping a card** plays its reaction on the mini board; the computer's replies fan out
    beneath it as smaller cards, and expanding goes deeper the same way. *Focus* lifts a card to
    the top with a trail of mini boards back to now.
  - The keyboard tree, the screen-reader names (which may keep the plain wording) and the rest of
    the decisions above stay as they are.
