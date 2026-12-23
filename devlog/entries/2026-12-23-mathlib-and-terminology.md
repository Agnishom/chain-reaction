+++
title = "Mathlib, and the standard terminology"
date = 2026-12-23
tags = ["theory", "nix", "decisions"]
items = ["mathlib", "lean-graphs"]
+++

# Mathlib, and the standard terminology

## Mathlib

- **Toolchain.** The theory now uses the official Lean 4.37.1 release, fetched by Nix
  (`nix/lean.nix`), instead of nixpkgs' build of Lean. Mathlib's olean cache is only valid for
  the exact toolchain that built it, and nixpkgs' Lean does not carry the release's commit hash.
  Mathlib is pinned to the matching tag, `v4.37.1`. The flake now supports the systems for which a
  release is pinned: `aarch64-darwin` and `x86_64-linux` (the latter untested).
- **Cache.** Mathlib is never built here: its oleans come from Mathlib's own cache.
  - In the dev shell, `lake exe cache get` fetches them (about two minutes; 7 GB unpacked).
  - For `nix flake check`, the fixed-output derivation `lean-packages` runs the same command,
    keeps only what does not depend on the platform (no `.git`, none of the `cache` tool's own
    build outputs), and is pinned by its hash. The `theory` check links those packages in as path
    dependencies (as git dependencies, Lake wants to clone them) and runs `lake build --wfail`.
  - When the manifest or the toolchain changes, the hash of `lean-packages` must be updated
    (tagged `lean-packages` in the flake).
- **Lean's module system.** Lake warns when a file that imports Mathlib is not a `module`, so the
  theory's files are now modules (`module`, `public import`, `@[expose] public section`). The
  check fails on Lake's warnings too (`--wfail`).
- `ChainReaction/Graph.lean` imports Mathlib's graphs but does not use them yet: moving to them is
  [an item of its own](../plan.md#lean-graphs).

## Terminology

The owner chose the standard terminology of chip-firing and sandpile theory: chips,
configurations, thresholds, firing, stabilization, odometers. Owners and captures, which have no
standard counterpart, keep their names. The whole project uses these terms: the rules in the
preamble, the engine, the theory, the UI and the devlog items. [The glossary](../../docs/glossary.md)
defines them and maps them to the commonly played game's words (orbs, critical mass, chain
reaction).
