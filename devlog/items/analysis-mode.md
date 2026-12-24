+++
title = "Analysis mode: play the computer with the game tree beside the board"
kind = "feature"
status = "done"
depends_on = ["play-vs-algorithm", "endless-animation"]
+++

# Analysis mode

Play against the computer while a panel beside the board shows the game tree from the current
position: best few moves with scores, others on click, two levels deep, expandable, with *focus*
to zoom into a branch. The game stays the main focus. Design:
[analysis-mode](../../docs/design/analysis-mode.md). Waits for `endless-animation`, which is
changing the same UI files.

**First build committed (2026-12-24):** working end to end (ranking in `crates/ai`, an `analyse` binding, a second worker, the tree panel), reviewed and fixed. The panel fills in about 60 ms on 5×5 and 100 ms on 9×6 at 20,000 nodes per ranking, and the computer's move is not delayed. The owner found the look sterile; the gamelike redesign is next ([design](../../docs/design/analysis-mode.md#a-gamelike-look-2026-12-24)).

**Done (2026-12-24)** ([entry](../entries/2026-12-24-analysis-mode-built.md)). Left open: ties
dominate under the coarse evaluation, so many moves share a value; late in a 9×6 game one second
only looks 2 plies ahead (no transposition table); an analysis update takes about 10 ms of main
thread with the CPU slowed 4×. Undo and reviewing a finished game are `analysis-undo` and
`game-review`.
