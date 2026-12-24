+++
title = "Undo in analysis mode"
kind = "feature"
status = "done"
depends_on = ["analysis-mode"]
+++

# Undo in analysis mode

Take back your last move and the computer's replies, back to your previous turn, repeatably.
Design: [analysis-mode](../../docs/design/analysis-mode.md) (the *Undo* bullet). Queued after the
gamelike redesign, which is changing the same files.

**Done (2026-12-24)** ([entry](../entries/2026-12-24-analysis-undo-built.md)): an Undo button in
the toolbar and Ctrl/Cmd+Z, in analysis mode only, take back your last move and the computer's
replies, repeatably back to your first turn; they work while the computer thinks (its search is
cancelled), during animations (skipped first) and after the game ended (reopened). The game is
rebuilt by replaying the moves left through the engine, and the panel shows the tree the position
had, as the analyst kept it. After review, a screen reader hears each undo, and Ctrl+Z works on
non-Latin layouts.

**Left open:** no redo (the owner's call, for now).
