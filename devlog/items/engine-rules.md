+++
title = "Implement the rules in the engine"
kind = "task"
status = "done"
depends_on = []
+++

# Implement the rules in the engine

Boards, legal moves, firing, stabilizations and the end of the game, in `crates/engine`, for
arbitrary connected graphs. Stabilizations fire in waves (every unstable vertex fires once, then
again), and stop when the configuration is stable or every vertex has fired, which happens
exactly when the stabilization never ends; the mover then wins. See
[the decisions](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md).


Done: see [the entry](../entries/2026-12-23-hotseat-slice.md).
