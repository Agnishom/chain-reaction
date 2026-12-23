+++
title = "Hot-seat play: the engine's rules, the WebAssembly interface and the board UI"
date = 2026-12-23
tags = ["engine", "web", "testing"]
items = ["engine-rules", "board-ui", "play-hotseat", "hotseat-review", "fires-at-most-n-minus-2", "theory-vs-engine"]
+++

# Hot-seat play: the engine's rules, the WebAssembly interface and the board UI

The first vertical slice is playable: several players take turns on one board in the browser.
Built by a workflow of agents (engine and interface, then the UI, then three reviews: rules
against an independent simulator, the UI in Chrome, the preamble's guidelines; then fixes), from
the [design studies](../../docs/design/hotseat/engine.md) and
[the owner's decisions](2026-12-23-endless-rule-and-hotseat-decisions.md). Checked again in
Chrome afterwards: a 3-player 3×3 game with captures, and a 2×2 game ending in a never-ending
stabilization (the mover wins, shown with ∞); no console errors.

## Engine (`crates/engine`)

- **Graphs:** the `Graph` trait (laws in its documentation, checked by property tests), grids,
  arbitrary graphs (`AdjacencyGraph`), and `ConnectedGraph`, whose smart constructor establishes
  the rules' side conditions once.
- **Boards:** an empty vertex has no owner by construction (`Content::Empty | Owned`, with a
  nonzero count). Typestates: `Stable` (offers legal moves) and `Placed` (a chip just added).
- **Stabilization:** waves, stopping when the board is stable or every vertex has fired, which is
  exactly when the stabilization never ends. The documentation cites the Lean theorems.
- **Games:** a setup (graph, players) and a history; the status is derived by replay. A game that
  is over holds how it ended, `Endless { winner }` or `NoOneCanPlace { outcome }`, so an endless
  game cannot be recorded as a draw.
- **Property tests** (proptest, on grids and random connected graphs): conservation; only the
  mover's chips move; each wave equals firing its vertices one by one; waves agree with random
  one-at-a-time orders (board, owners and odometer); the stopping test agrees with brute-force
  cycle detection; every game ends within 2m − n + 1 moves, only the last move never stabilizes
  and its mover wins; skipping; replay. Mutations (dropping captures, ignoring skips) were
  checked to fail them.

## Interface (`crates/wasm`)

- A `Game` handle; its inputs and outputs are plain serde types whose TypeScript declarations
  tsify generates as discriminated unions. Illegal moves and bad setups come back as values.
- **Deviation:** tsify 0.5.8 deprecates its `into_wasm_abi` attributes (a failed conversion leaks
  memory), so the bindings take and return `tsify::Ts<T>` instead; the declarations are the same.
- The interface's own test checks every report of random games against the rules using only
  interface data (thresholds, placement, waves, captures, stopping, skips, the end).
- New crates in `Cargo.lock`: tsify, serde-wasm-bindgen, js-sys and their dependencies.

## UI (`web/`)

- `BoardView` is presentational (it knows neither the engine nor turns), so the network and
  algorithm modes and the explainers can reuse it. Moves come from a `MoveSource`; a `Match`
  controller asks the seat, plays the move through the engine and plays the animation back.
- Cells show threshold − 1 slots filled with the owner's glyph; a full cell gets a thick border.
  Players have Okabe–Ito colours, adjusted for contrast in each theme, and a shape each; the
  palette is tested for contrast.
- Animation wave by wave from the engine's report (the UI computes no game state), ramping from
  300 ms to 60 ms per wave and capped at 5 s, with a reduced-motion mode; replay and skip.
- Keyboard play (a grid with a roving tab stop), touch, phone width (the board takes the height
  left over), light and dark themes, the setup in the URL (normalised on load).
- Tests: vitest and fast-check on the pure logic (timeline, setup parsing, navigation, the match
  controller with a fake engine, palette contrast); a new flake check, `web-test`, runs them.
- Tag names: `wasm-interface-types` and `player-identity`, since the design studies in `docs/`
  mention the planned names literally.

## Found along the way

- A finite stabilization of a move seems never to fire more than n − 2 vertices
  ([question](../plan.md#fires-at-most-n-minus-2)).
- [Testing the Lean theory against the engine](../plan.md#theory-vs-engine) is still to do; the
  engine is tested against a Rust reference only.
- The owner is asked to [try it](../plan.md#hotseat-review).
