+++
title = "Decided: a progress bar while online play downloads"
date = 2026-12-24
tags = ["web", "decision"]
items = ["net-load-progress"]
+++

The owner asked whether hosting shows a loading bar while it downloads the network's module; it
does not (only "Opening the game…"). Queued as [net-load-progress](../items/net-load-progress.md),
after `game-review`: the page streams the `.wasm` itself and measures against the raw size the
build records (a compressed response's `Content-Length` would give the wrong total), with a head
start on hover or focus of *Host online*. The lead's calls are in the
[design note](../../docs/design/wasm-split.md#a-progress-bar-for-the-networks-module-2026-12-24).
