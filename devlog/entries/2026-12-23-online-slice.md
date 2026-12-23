+++
title = "Online play works in the browser"
date = 2026-12-23
tags = ["network", "web", "progress"]
items = ["network-protocol", "play-online", "online-review"]
+++

# Online play works in the browser

The online slice is in: the protocol crate, the iroh transport, the WebAssembly bindings and the
lobby in the UI. Following the [design](../../docs/design/online.md), a multi-agent workflow built
it in stages, reviewed it from three angles (trust in peers, transport failures, the browser), and
fixed what the [review](2026-12-23-online-review.md) found.

I then checked it by hand in Chrome, through the public relays. On a 3×3 board, the host opened a
game with one seat open; a second tab joined from the link, and the moves, including a capture,
showed the same in both tabs. Reloading the guest's tab brought back its seat and the game, and
its next move reached the host. Closing it showed its seat as disconnected. There were no console
errors.

The gates: `cargo test` (engine 19, protocol 14 properties, net sessions 23, wasm 8), Clippy and
rustfmt, and the web checks (48 tests). `nix flake check` passes on the committed tree. The
owner's points to try are in [online-review](../items/online-review.md).
