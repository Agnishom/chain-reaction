+++
title = "Analysis mode: one consistent study, drawn as a tree"
date = 2026-12-24
tags = ["web", "algorithm", "analysis"]
items = ["analysis-mode"]
+++

Built from the owner's feedback on the first version (sterile, no coordinates, no link between
board and panel, every move "equally strong", a reload after each move, about 700 ms of lag).
Design: [analysis-mode](../../docs/design/analysis-mode.md).

- **The search.** One study per position (`crates/ai/src/search/study.rs`), deepening one step
  (your move to your next turn) at a time for about a second, so a move's value always equals its
  best reply's. Each move gets its line, the top moves a risk spread, and equal moves are grouped.
  Expanding a node searches it to the remaining depth under one deadline. The worker sends only
  what changed at each depth.
- **The panel.** A left-to-right tree of cards with mini boards drawn as a few SVG paths, a
  tug-of-war bar, crowns, and cell names with what a move does. The board shows coordinates,
  ranked ghost-chip hints (dots on a long best run), and hovering links board and panel both ways.
  Play from a card (or P); after a real move the tree re-roots instead of reloading.
- **Lag.** The first version drew 86,000–113,000 elements; now about 700. In the owner's Chrome a
  board click took 40 ms to the next paint (dev build), with no long tasks while the study ran.
- **Review.** Two reviewers raised 13 findings; 11 fixed, one partly (the spread of every move in a
  long run is not measured), one for clicks only (analysis updates are still ~10 ms at a 4× CPU
  slowdown).
- **Depth.** One second reaches 2 steps (4 plies) on 5×5 and early on 9×6, but only 1 step later
  on 9×6. A transposition table is the obvious lever.
