+++
title = "Split the WebAssembly: load networking only for online play"
kind = "task"
status = "done"
depends_on = ["analysis-mode"]
+++

# Split the WebAssembly in two

A small module (engine, AI, analysis) loaded at start, and the iroh networking in a second module
loaded only when hosting or joining. Design: [wasm-split](../../docs/design/wasm-split.md). Waits
for `analysis-mode`, which is changing the wasm crate.

**Done (2026-12-24)** ([entry](../entries/2026-12-24-wasm-split-built.md)): a hot-seat visit
downloads 0.72 MB (0.17 MB brotli) instead of 6.8 MB (1.33 MB brotli); online play fetches the
network's module, 4.5 MB (1.1 MB brotli), when a game is hosted or a join link opened. A tab
loaded before a deploy that changed the network's files asks for a reload (`notLoaded`) rather
than showing the browser's error.

**Left open:** the computer's and the analysis's workers, also loaded on demand from hashed files,
still fail after such a deploy with their fault's raw text.
