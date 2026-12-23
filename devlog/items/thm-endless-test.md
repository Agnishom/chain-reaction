+++
title = "A stabilization never ends exactly when every vertex fires"
kind = "theorem"
status = "done"
depends_on = ["lean-rules", "thm-infinite-fires-all"]
+++

# A stabilization never ends exactly when every vertex fires

On a connected graph (`diverges_iff_exists_legal_forall_mem`); a finite stabilization leaves
some vertex unfired (`Stabilizes.exists_not_mem`). This is the engine's stopping test. See
[the entry](../entries/2026-12-23-lean-theory-of-firing.md).
