+++
title = "Split the WebAssembly: load networking only for online play"
kind = "task"
status = "open"
depends_on = ["analysis-mode"]
+++

# Split the WebAssembly in two

A small module (engine, AI, analysis) loaded at start, and the iroh networking in a second module
loaded only when hosting or joining. Design: [wasm-split](../../docs/design/wasm-split.md). Waits
for `analysis-mode`, which is changing the wasm crate.
