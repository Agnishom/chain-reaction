+++
title = "The app's size, and splitting the WebAssembly"
date = 2026-12-24
tags = ["decision", "web", "build"]
items = ["wasm-split", "deploy-web"]
+++

Measured from `nix build .#web` at `264a057`: 6.7 MB raw, 1.94 MB gzip, 1.31 MB brotli in total,
of which the `.wasm` file is 6.45 MB raw (1.87 MB gzip, 1.25 MB brotli); the UI's JavaScript is
159 KB, each worker 26 KB, the CSS 26 KB. The engine alone was about 0.3 MB before online play;
iroh and its TLS and relay code make up most of the rest. The release profile uses
`opt-level = 3` with LTO and no `wasm-opt`.

The owner chose to split the WebAssembly so that only online play loads the networking. The
lead's calls are in [the design note](../../docs/design/wasm-split.md). Building for size
(`opt-level = "z"`, `wasm-opt -Oz`) was set aside for now, since it may slow the search; serving
brotli is a matter for `deploy-web`.
