+++
title = "Preview a long reaction before making the move"
kind = "feature"
status = "done"
depends_on = ["endless-animation"]
+++

# Preview a long reaction before making the move

A click on a cell whose reaction goes beyond its neighbours first plays the reaction faded, with
Explode and Cancel buttons drawn over the board. A start-screen option, on by default. Design:
[reaction-preview](../../docs/design/reaction-preview.md). Waits for `endless-animation`, which is
changing the same UI files.

**Done (2026-12-24):** see [the entry](../entries/2026-12-24-reaction-preview-built.md).
