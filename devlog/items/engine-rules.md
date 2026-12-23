+++
title = "Implement the rules in the engine"
kind = "task"
status = "open"
depends_on = []
+++

# Implement the rules in the engine

Boards, legal moves, toppling, chain reactions and the end of the game, in `crates/engine`, for
arbitrary connected graphs. Until [the early end](engine-early-end.md) is justified, a chain
reaction that never stops must be detected honestly (for instance with the turn bound).
