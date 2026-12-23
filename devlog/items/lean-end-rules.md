+++
title = "The end rules in Lean"
kind = "task"
status = "open"
depends_on = ["end-rules-choice", "lean-rules"]
+++

# The end rules in Lean

The theory formalizes the Most chips rule. Add Elimination, One owner, Fixed horizon and Misère
as in [docs/design/end-rules.md](../../docs/design/end-rules.md). Two first theorems: under
Elimination, the mover of a stabilization that never ends is the last player left; and putting a
player out during a stabilization or after it is the same.
