+++
title = "Random and hexagonal boards: decisions"
date = 2026-12-23
tags = ["web", "engine", "decisions"]
items = ["random-boards"]
+++

# Random and hexagonal boards: decisions

The owner asked for boards other than the classic grid, chosen on the start screen: a larger grid
with some cells removed. The owner decided:

- A random board removes about 15–30 % of the cells, in pairs mirrored through the centre. It
  stays connected, and every cell keeps at least 2 neighbours.
- The start screen offers *Classic / Random / Hexagon*, with a preview of the random board and a
  reroll button.
- A hexagonal board is rows × cols of hexagons with every other row shifted by half a cell, as in
  Hexplode; it is always full (no holes).

The design, with my own calls (a general induced subgraph in the engine, the board sent as data
rather than as a seed, a seeded generator in the protocol crate, a bitmask in the URL), is in
[docs/design/boards.md](../../docs/design/boards.md).
