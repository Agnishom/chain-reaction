+++
title = "Play against the algorithm"
kind = "feature"
status = "done"
depends_on = ["play-hotseat", "algorithm-baselines"]
+++

# Play against the algorithm

A single player against the algorithm, which runs in a Web Worker with a time budget. The first
slice: [docs/design/play-vs-computer.md](../../docs/design/play-vs-computer.md). The owner's
direction (2026-12-23): get it working end to end first; tune later.

**First slice done (2026-12-24):** *Against the computer* on the start screen; one strength, Search in a Web Worker with about 0.5 s a move. Strength levels and tuning are later work. See [the entry](../entries/2026-12-24-computer-opponent.md).
