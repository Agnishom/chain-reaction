+++
title = "Project setup"
date = 2026-12-23
tags = ["setup", "nix", "decisions"]
+++

# Project setup

## Decisions

- **Stack** (owner's choice): Rust for the engine, the algorithm and networking, compiled to
  WebAssembly for the browser; TypeScript and Svelte (Vite) for the web UI and explainer pages;
  Lean 4 for the theory. Networking is to use iroh.
- **Preamble** extended with principles adapted from another project of the owner's: development
  process, functional and type-driven programming (Rust and Lean sections), web UI, networked
  play, algorithm, explainer pages, documentation. The owner removed a "core commitments" section
  (Lean as the single contract, one codebase) and reworked networked play: messages may carry
  redundancy (the whole history, the state), which the receiver validates; a game is its setup
  (the graph, the players) and its history.
- **Toolchain from nixpkgs** (nixos-unstable, pinned in `flake.lock`): Lean 4.35.0, Rust 1.99.1
  (with `lld` for the `wasm32-unknown-unknown` target), `wasm-bindgen-cli` 0.2.130, Node 24. No
  overlays were needed.
- **Strictness:** Rust lints in `Cargo.toml` deny all warnings, Clippy's pedantic group,
  `unwrap`/`expect`/`panic`/indexing, wildcard matches on enums, and forbid `unsafe`. TypeScript
  is `strict` with `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`; ESLint uses
  typescript-eslint's strict type-checked rules with exhaustive `switch`. Lean treats warnings as
  errors and requires docstrings.
- **The devlog index is generated** by `tools/devlog` (`nix run .#devlog-index`), and a flake
  check fails when it is stale. Entries carry TOML front matter.

## What exists

- `crates/engine`: a `Graph` trait (laws: symmetry, irreflexivity, closure, checked by property
  tests) and the grid graph. No game rules yet.
- `crates/wasm`: bindings exposing the grid to the browser.
- `web/`: a placeholder page that shows each cell's critical mass, computed by the engine.
- `theory/`: the grid graph in Lean, with kernel-checked examples.
- `nix flake check`: Rust tests, Clippy, rustfmt, the web build, svelte-check, ESLint, Prettier,
  the Lean build, tagref, Markdown links, the devlog index, nixfmt and ShellCheck.

## Next

Settle the open questions about the rules ([open.md](../open.md)) before writing the engine.
