# Boards: design

As decided with the owner on 2026-12-23 ([entry](../../devlog/entries/2026-12-23-random-boards.md)).
The web UI offers three kinds of board: the classic grid, a random board (a grid with holes), and
a hexagonal board.

## Decisions

- **A random board is a grid with holes.** Take the `rows × cols` grid of the setup and remove
  some of its cells. What is left is the induced subgraph: two remaining cells are adjacent when
  they are next to each other. A cell's threshold is still its degree, so cells next to a hole
  fire sooner.
- **It looks designed and plays fairly.**
  - About 15–30 % of the cells are removed, in pairs that mirror through the centre of the grid:
    the board has point symmetry.
  - The board stays connected, and every remaining cell keeps at least 2 neighbours. A cell
    with 1 neighbour would fire on a single chip.
- **A hexagonal board is rows × cols of hexagons, staggered.** Every other row is shifted by half
  a cell, so each cell has up to 6 neighbours and fires at 6 chips inside the board, as in
  Hexplode (1983). It uses the same rows and columns controls and the same defaults as the
  square board. Hexagonal boards are always full: only square boards get holes.
- **The start screen chooses the board.** A choice of *Classic / Random / Hexagon* sits next to
  rows, columns and players. Under *Random* there is a preview of the board, with a reroll button
  (a shuffle icon with a tooltip). The board you see is the board you play.

## How it is built (the lead's calls)

- **Engine.** The engine gets a general induced subgraph: a graph restricted to a set of its
  vertices, `Induced<G>`, which implements `Graph`. The laws of `Graph` are property-tested on
  it, as for the other graphs. Its vertices on a grid are the remaining `Cell`s, so the UI keeps
  rows and columns. The rules do not change, since they already hold on any connected graph, and
  so does the Lean theory.
- **The hexagonal grid** is a new graph of the engine, `HexGrid`, with `Cell`s in offset
  coordinates: odd rows are shifted right by half a cell. Its neighbours are the 2 cells in the
  same row and the 2 in each adjacent row that touch the cell. The laws of `Graph` are
  property-tested on it, and examples check degrees (a corner, an edge, the interior).
- **A board is data; randomness stays at the edge.**
  - The protocol's setup gains `board`: `Classic`, `Holes(cells)` or `Hexagon`. `cells` lists the
    removed cells of the square grid, in row-major order.
  - As built: a hole has its own type, `Hole` (`grid::Hole` in the protocol, `Hole` in the
    WebAssembly interface), not `Vertex`. A hole is numbered over the whole grid
    (`row · cols + col`), while a vertex numbers only the cells left, so the two differ as soon
    as a hole comes before a cell. Both are a bare number on the wire, so the encoding did not
    change. In TypeScript both are `number`, so the names document the difference but the
    compiler does not enforce it.
  - A received board is checked as any setup is: the cells are in range and listed once, and the
    rest is connected with at least two cells. Symmetry and the minimum degree belong to the
    generator, not to the rules, so they are not required of a board received from a peer.
  - The generator is a pure function `random_board(rows, cols, seed)` in the protocol crate, built
    on a seeded generator from a mature crate. It is deterministic given the seed. Properties
    test what it promises:
    - symmetry, connectedness, the minimum degree, and the removed fraction;
    - that it always returns a valid board;
    - what happens on grids too small to hold any holes.

    The UI draws the seed (`crypto.getRandomValues`), so the engine has no hidden randomness.
- **Vertices** are the remaining cells, numbered in row-major order. `GameView.cells` lists them
  with their rows and columns. The start screen's preview computes the same cells from the setup
  alone (`cellsOf` in `web/src/lib/layout.ts`). A property test (`layout.test.ts`, which loads the
  engine's WebAssembly module in vitest) checks that it agrees with the engine on every kind of
  board, so the board you see is the board you play. The board view leaves gaps for the holes,
  and lays out a hexagonal board as staggered hexagons, with keyboard navigation over its six
  directions.
- **Messages carry the board itself, not the seed**, so a game does not depend on the version of
  the generator. The protocol's `VERSION` goes up, `[ref:protocol-version]`.
- **No setup in the URL** (owner, 2026-12-23). The start screen remembers the last choices in the
  browser's local storage, the board kind included (see the start-screen decisions).
- **The web UI, as built.**
  - The start screen keeps one setup, and every change goes through one function (`choose` in
    `web/src/lib/setup.ts`). Its result is always a setup the start screen offers: a rule the
    players allow, a board the engine accepts, and a horizon within the board's bounds. A random
    board is drawn again when the rows or columns change, since its holes belong to its size.
  - The kept text carries the holes themselves (`board=holes&holes=4,31`), not the seed. The
    engine decides whether a kept board is valid; if it is not, the board falls back to Classic.
  - The board choice is one row: a spacer, the segmented control and the reroll button. The
    spacer keeps the control centred. On a narrow screen it shrinks first, and then the segments'
    padding does, so the row fits a 320px screen without scrolling sideways (checked in a
    browser at 320, 340, 360, 384 and 480px).
  - The board view places each cell on a CSS grid, so holes are gaps. A hexagon takes two
    column tracks and four row tracks, so each row overlaps the next by a quarter. Its button is
    clipped to the hexagon, which it draws in SVG.
  - Keyboard: Left and Right go to the next cell of the row, and Up and Down to the next row that
    has cells, in the same column or else to the nearest cell. So no row is passed over, and
    every cell can be reached. On hexagons, Up and Down keep the offset column, so the focus
    zigzags straight up or down, and Shift with Up or Down goes to the other neighbour. Each of
    the six neighbours is one key press away. `navigation.test.ts` checks these as properties.
