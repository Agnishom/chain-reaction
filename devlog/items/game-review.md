+++
title = "Analyse a finished game"
kind = "feature"
status = "active"
depends_on = ["analysis-mode"]
+++

# Analyse a finished game

After any game (hot-seat, against the computer, online), *Analyse* on the game-over banner opens
the game in a review: step through the moves with the analysis tree at each position, each
played move rated against the best, and a chart of the advantage. Design:
[analysis-mode](../../docs/design/analysis-mode.md#analysing-a-finished-game-2026-12-24).

**Running (2026-12-24):** built in sequence by workflow `wf_dc8f049d-76f` (wasm-split, then analysis-undo, then game-review), each built, reviewed, fixed and committed on its own; then the lead checks them in Chrome. Without the session, continue from the last commit and the design notes.
