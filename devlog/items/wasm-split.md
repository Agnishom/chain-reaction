+++
title = "Split the WebAssembly: load networking only for online play"
kind = "task"
status = "active"
depends_on = ["analysis-mode"]
+++

# Split the WebAssembly in two

A small module (engine, AI, analysis) loaded at start, and the iroh networking in a second module
loaded only when hosting or joining. Design: [wasm-split](../../docs/design/wasm-split.md). Waits
for `analysis-mode`, which is changing the wasm crate.

**Running (2026-12-24):** built in sequence by one workflow (wasm-split, then analysis-undo, then game-review), each built, reviewed, fixed and committed on its own; then the lead checks them in Chrome. Without the session, continue from the last commit and the design notes.
