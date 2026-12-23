+++
title = "Play on random and hexagonal boards"
kind = "feature"
status = "done"
depends_on = ["start-screen"]
+++

# Play on random and hexagonal boards

A grid with holes, or staggered hexagons, chosen on the start screen. See [docs/design/boards.md](../../docs/design/boards.md).
Waits for the start screen, whose workflow edits the same files.

**Done (2026-12-23).** Built by workflow `wf_5aa2175f-ad8`; its seven review findings settled
by `wf_855fb6fd-371` (most were already fixed; one new conversion test). Checked in Chrome: the
random preview is point-symmetric and is the board played, reroll changes it, holes are gaps
with lower thresholds, hexagonal boards are staggered with the right neighbours and fire
correctly. See [the entry](../entries/2026-12-23-boards-and-end-rules.md).
