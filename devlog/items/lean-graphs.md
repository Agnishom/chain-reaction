+++
title = "Base the theory's graphs on Mathlib"
kind = "task"
status = "done"
depends_on = ["mathlib"]
+++

# Base the theory's graphs on Mathlib

Replace the hand-made `Graph` structure in `theory/` with Mathlib's `SimpleGraph` on a
finite vertex type, so that the library's lemmas apply.

Done: `ChainReaction/Graph.lean` uses `SimpleGraph`; the grid is `pathGraph m □ pathGraph n`
([entry](../entries/2026-12-23-lean-theory-of-firing.md)).
