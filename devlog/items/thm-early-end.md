+++
title = "Ending once every vertex has one owner does not change the outcome"
kind = "theorem"
status = "dropped"
depends_on = ["thm-someone-can-place", "thm-turn-bound", "thm-no-draws"]
+++

# Ending once every vertex has one owner does not change the outcome

Dropped: the claim is false. A vertex that fires down to no chips becomes empty, so a board on
which every vertex is the mover's need not stay so, and other players can place again. See
[the corrections](../entries/2026-12-23-endless-rule-and-hotseat-decisions.md).

Refuted in Lean: `allA_then_B_wins` (`Counterexamples.lean`) is a 3×3 game in which every
vertex becomes A's, yet B goes on to win.
