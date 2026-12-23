+++
title = "Base the theory's graphs on Mathlib"
kind = "task"
status = "open"
depends_on = ["mathlib"]
+++

# Base the theory's graphs on Mathlib

Replace the hand-made `Graph` structure in `theory/` with Mathlib's `SimpleGraph` on a
finite vertex type, so that the library's lemmas apply.
