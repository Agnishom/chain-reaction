+++
title = "A progress bar while the network's module downloads"
kind = "feature"
status = "done"
depends_on = ["wasm-split"]
+++

# A progress bar while the network's module downloads

*Host online* and join links download the network's module (about 1.6 MB as GitHub Pages sends
it), and today the page shows only "Opening the game…" or "Joining…". The page fetches the
`.wasm` itself and shows a progress bar against the raw size recorded at build time, with a head
start when the pointer or focus reaches *Host online*. Queued after `game-review`, which changes
the same UI files. Design: [wasm-split](../../docs/design/wasm-split.md#a-progress-bar-for-the-networks-module-2026-12-24).

**Done (2026-12-25)** ([entry](../entries/2026-12-25-net-load-progress.md)).
