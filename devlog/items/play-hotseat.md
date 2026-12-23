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
in [this entry](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md).
