+++
title = "Package Mathlib for the Nix build"
kind = "task"
status = "done"
depends_on = []
+++

# Package Mathlib for the Nix build

The theory wants Mathlib (graphs, finite sets). `nix flake check` must stay pure, so its sources
and build must come through the flake.
