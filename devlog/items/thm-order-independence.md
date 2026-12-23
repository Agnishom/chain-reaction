+++
title = "The order of firing does not change a move"
kind = "theorem"
status = "done"
depends_on = ["lean-rules"]
+++

# The order of firing does not change a move

Chip counts: any two stabilizations fire the same vertices equally often and end in the same
configuration, and either every legal order stops or none does (least action principle;
`Abelian.lean`). Owners: two stabilizations of the same move give the same board
(`Board.play_eq_of_isMove`). See [the entry](../entries/2026-12-23-lean-theory-of-firing.md).
