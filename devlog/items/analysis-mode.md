+++
title = "Analysis mode: play the computer with the game tree beside the board"
kind = "feature"
status = "open"
depends_on = ["play-vs-algorithm", "endless-animation"]
+++

# Analysis mode

Play against the computer while a panel beside the board shows the game tree from the current
position: best few moves with scores, others on click, two levels deep, expandable, with *focus*
to zoom into a branch. The game stays the main focus. Design:
[analysis-mode](../../docs/design/analysis-mode.md). Waits for `endless-animation`, which is
changing the same UI files.
