+++
title = "Does a finite stabilization of a move leave two vertices unfired?"
kind = "question"
status = "open"
depends_on = []
+++

# Does a finite stabilization of a move leave two vertices unfired?

Observed while building the engine: on every stable board of grids up to 3×4, and on 3,000
random connected graphs of up to 7 vertices, a move whose stabilization ends fired at most
n − 2 vertices (7 of 9 on the 3×3 grid, matching the Lean example). We proved that some vertex is
left unfired; if two always are, the engine could stop one vertex earlier. A mutant engine that
stops at n − 1 passes every test, so the tests cannot tell. See
[the entry](../entries/2026-12-23-hotseat-slice.md).
