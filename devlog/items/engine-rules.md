+++
title = "Implement the rules in the engine"
kind = "task"
status = "active"
depends_on = []
+++

# Implement the rules in the engine

Boards, legal moves, firing, stabilizations and the end of the game, in `crates/engine`, for
arbitrary connected graphs. Stabilizations fire in waves (every unstable vertex fires once, then
again), and stop when the configuration is stable or every vertex has fired, which happens
exactly when the stabilization never ends; the mover then wins. See
[the decisions](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md).

In progress (started 2026-12-23): the hot-seat slice is being built by a background workflow in
a Claude Code session: engine and WebAssembly interface first, then the UI, then reviews (rules,
UI in the browser, the preamble's guidelines) and fixes. Defaults and dependencies were decided
in [this entry](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md); the design studies
the workflow builds on are in [docs/design/hotseat/](../../docs/design/hotseat/engine.md). If
the session ended before the workflow finished, its partial work is uncommitted in the working
tree: review it, or restart the slice from the design studies.
