+++
title = "First decisions on the rules"
date = 2026-12-23
tags = ["rules", "decisions"]
+++

# First decisions on the rules

Decided by the owner:

- **A chain reaction that never stops makes the game a draw.**
- **One orb per turn.**

Left open on purpose:

- **Order of toppling.** The owner expects exploration to show whether the order matters for
  colours; no order is prescribed yet. See [open.md](../open.md).

Notes:

- Whether a chain reaction stops depends only on the orb counts, which evolve as in a chip-firing
  game (the colours never affect the counts). For chip-firing, the theory (Björner, Lovász and
  Shor, 1991, cited from memory, not yet checked) says that whether the process stops does not
  depend on the toppling order, and bounds how long a process that stops can run. If that holds,
  "draw" is well defined even without a prescribed order, and the engine can detect it by a bound
  on the number of topplings. Both are to be proved in Lean before the engine relies on them.
- Under the preamble's rules, a player who owns every orb keeps toppling. If that never stops, the
  game is a draw rather than a win for them. This interacts with the open question of when the
  game ends.
