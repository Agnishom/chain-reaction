+++
title = "Play with others on one computer"
kind = "feature"
status = "active"
depends_on = ["engine-rules", "board-ui"]
+++

# Play with others on one computer

Several players take turns on one board in the browser.

In progress (started 2026-12-23): the hot-seat slice is being built by a background workflow in
a Claude Code session: engine and WebAssembly interface first, then the UI, then reviews (rules,
UI in the browser, the preamble's guidelines) and fixes. Defaults and dependencies were decided
in [this entry](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md); the design studies
the workflow builds on are in [docs/design/hotseat/](../../docs/design/hotseat/engine.md). If
the session ended before the workflow finished, its partial work is uncommitted in the working
tree: review it, or restart the slice from the design studies.
