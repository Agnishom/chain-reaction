+++
title = "Random and hexagonal boards, and end rules, are in"
date = 2026-12-23
tags = ["engine", "web", "rules", "progress"]
items = ["random-boards", "end-rules-choice", "docs-architecture"]
+++

# Random and hexagonal boards, and end rules, are in

- **Engine:** `Induced<G>`, a graph restricted to some of its vertices, and `HexGrid`, odd rows
  shifted right; the graph laws are property-tested on both. `game::Setup` carries an `EndRule`
  (Elimination by default, Most chips, One owner, Fixed horizon, Misère), checked by a smart
  constructor; players who are out are skipped. Engine tests: 78.
- **Protocol:** the setup carries the board (classic, holes, hexagon) and the rule, checked once
  in `Rules::new`; `random_board(rows, cols, seed)` draws the symmetric boards the owner asked
  for; the protocol's version is 2.
- **Web:** the start screen offers Classic / Random / Hexagon, with a preview and a reroll, and
  the rule under *Advanced*; the board view draws holes and hexagons, with keyboard navigation
  over six directions; the game-over banner names each end; an info button shows the rule. Web
  tests: 68.
- **Architecture:** `docs/architecture.md` describes the web app as built, from the engine to the
  UI; fact-checked against the code.

Decided while building, all in the design notes: an endless *h*-th move under Fixed horizon wins
for its mover; Up and Down on hexagonal boards zigzag, with Shift for the other neighbour; holes
are numbered on the full grid, separately from vertices.

Checked in Chrome: every board kind, a capture on each, the rule's info, and an endless ending
on 2×2. Not yet seen in a browser: an Elimination, One owner or Misère ending (their texts are
unit-tested), and online play on the new boards.
