+++
title = "A never-ending stabilization comes within 2m − n + 1 turns"
kind = "theorem"
status = "done"
depends_on = ["lean-rules"]
+++

# A never-ending stabilization comes within 2m − n + 1 turns

A stable board holds at most $2m - n$ chips. See the [decisions on the rules](../entries/2026-12-23-rules-decisions.md).

Proved: `total_add_card_le_of_stable`, `diverges_of_lt_total` (`TurnBound.lean`), and in
moves `Board.Plays.length_add_card_le`, `Board.Plays.diverges_addChip` (`Game.lean`)
([entry](../entries/2026-12-23-lean-theory-of-firing.md)).
