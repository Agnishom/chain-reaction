+++
title = "A progress bar while the network's module downloads"
date = 2026-12-25
tags = ["web", "build"]
items = ["net-load-progress"]
+++

*Host online* and join links now show a slim bar under "Opening the game…" or "Joining…" while the
network's module (4,535,915 bytes raw) downloads, as the [design
note](../../docs/design/wasm-split.md#a-progress-bar-for-the-networks-module-2026-12-24) planned.
The page fetches the `.wasm` itself and counts its body against the size scripts/build-wasm records
beside the module. More bytes than recorded show an indeterminate bar. After 5 s without a byte,
the bar says "Slow connection". The bar appears only after 300 ms, so a cached module shows none.
The download starts early when the pointer enters *Host online* or focus reaches it.

The calls made while building are in the note's *As built*: the size comes from the build script,
not from Vite, which would have needed Node's types and so a networked `npm install`.

In `network.ts`, the memoised loader is renamed `loadNetOnce`, so that it no longer shares its name
with `net.ts`'s `loadNet`, which it calls.

Tests: a property test over random splittings of a body into chunks checks that the tracker passes
the bytes through unchanged and counts each one as it is read. It also checks that the share is
undefined exactly when more bytes arrive than expected. Unit tests cover the stall, a failed
download, a failed response and a second download. The build emits the network's `.wasm` once, and
its size and address only in the network's chunk.

Checked in Chrome against the built site, served locally by a scratch server that sends the
network's `.wasm` slowly, stalls at 40% and then drops the connection, so that the module never
loads and the page never contacts iroh's relays. Checked: the bar on the start screen and under
"Joining…" on a join link, the 300 ms delay, "Slow connection" after the stall, the indeterminate
look (forced by removing the bar's value), the `notLoaded` message after the drop, and the head
start (hovering *Host online* requests the module, with no bar). The check found three faults in
the bar's style, now fixed: the track was invisible in the light theme (`--pill-bg` is white
there), the bar had no width (a percentage of a container that shrinks to fit it), and it was
centred under a left-aligned status. The dark theme was not checked: it follows the system's
setting.
