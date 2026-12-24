+++
title = "Preview a long reaction before making the move"
kind = "feature"
status = "active"
depends_on = ["endless-animation"]
+++

# Preview a long reaction before making the move

A click on a cell whose reaction goes beyond its neighbours first plays the reaction faded, with
Explode and Cancel buttons drawn over the board. A start-screen option, on by default. Design:
[reaction-preview](../../docs/design/reaction-preview.md). Waits for `endless-animation`, which is
changing the same UI files.

**Running (2026-12-24):** workflow `wf_1e3e75bc-8ed` (builder, one UI reviewer, fixes); then the lead checks it and commits.
