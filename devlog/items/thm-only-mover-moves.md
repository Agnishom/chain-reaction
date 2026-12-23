+++
title = "Only the mover's chips move"
kind = "theorem"
status = "done"
depends_on = ["lean-rules"]
+++

# Only the mover's chips move

During a stabilization started by a player, every vertex that fires is that player's. See the
[decisions on the rules](../entries/2026-12-23-rules-decisions.md).

Proved: `Board.owner_eq_of_unstable` and the closed form of the owners after a move,
`Board.owner_fireAll_addChip` ([entry](../entries/2026-12-23-lean-theory-of-firing.md)).
