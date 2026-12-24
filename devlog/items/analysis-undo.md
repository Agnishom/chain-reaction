+++
title = "Undo in analysis mode"
kind = "feature"
status = "active"
depends_on = ["analysis-mode"]
+++

# Undo in analysis mode

Take back your last move and the computer's replies, back to your previous turn, repeatably.
Design: [analysis-mode](../../docs/design/analysis-mode.md) (the *Undo* bullet). Queued after the
gamelike redesign, which is changing the same files.

**Running (2026-12-24):** built in sequence by one workflow (wasm-split, then analysis-undo, then game-review), each built, reviewed, fixed and committed on its own; then the lead checks them in Chrome. Without the session, continue from the last commit and the design notes.
