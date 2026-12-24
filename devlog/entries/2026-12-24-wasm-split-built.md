+++
title = "The WebAssembly split in two: online play loaded on demand"
date = 2026-12-24
tags = ["web", "build"]
items = ["wasm-split"]
+++

Built as the [design note](../../docs/design/wasm-split.md) says, with the calls it records under
*As built*. `crates/wasm` keeps the game, the computer and the analysis; `crates/wasm-net` holds
iroh, the protocol's host and guest, and the QR code of the join link; the types they share are in
`crates/wasm-interface`, which has no bindings. The page imports the network's module dynamically
(`web/src/lib/net.ts`, loaded by `network.ts`) on *Host online*, and at once, alongside the
engine's, when it opens on a join link; meanwhile it shows "Opening the game…" or "Joining…". Both modules are built without the "name" section, and the flake's `wasm-budget`
check holds the engine's module under 640,000 bytes.

Measured from `nix build .#web` before (`6244740`) and after, in bytes (raw / gzip -9 / brotli
-q 11):

| Asset                    | Before                            | After                             |
| ------------------------ | --------------------------------- | --------------------------------- |
| engine's `.wasm`         | 6,592,669 / 1,899,232 / 1,265,078 | 508,030 / 151,297 / 114,985       |
| network's `.wasm`        | (in the above)                    | 4,538,987 / 1,591,186 / 1,097,677 |
| page script              | 189,244 / 62,648 / 54,933         | 175,029 / 59,186 / 52,448         |
| network's script         | (in the above)                    | 23,865 / 6,777 / 5,933            |
| computer's worker        | 26,621 / 7,302 / 6,387            | 10,542 / 3,707 / 3,291            |
| analysis worker          | 27,533 / 7,700 / 6,781            | 11,456 / 4,114 / 3,662            |
| stylesheet, `index.html` | 32,060 + 400                      | 32,060 + 400                      |
| all                      | 6,868,527 / 1,983,638 / 1,339,127 | 5,300,369 / 1,823,020 / 1,283,940 |

What a visit downloads, checked in headless Chrome (which files load), in the same units:

| Visit                       | Before                            | After                             |
| --------------------------- | --------------------------------- | --------------------------------- |
| hot-seat                    | 6,814,373 / 1,968,636 / 1,325,959 | 715,519 / 217,236 / 173,377       |
| against the computer        | 6,840,994 / 1,975,938 / 1,332,346 | 726,061 / 220,943 / 176,668       |
| analysis                    | 6,868,527 / 1,983,638 / 1,339,127 | 737,517 / 225,057 / 180,330       |
| online (host, or join link) | 6,814,373 / 1,968,636 / 1,325,959 | 5,278,371 / 1,815,199 / 1,276,987 |

A hot-seat visit is 9.5 times smaller raw and 7.6 times smaller in brotli; an online one is a
little smaller too, from the stripped names. The workers shrank because the engine's bindings no
longer carry the network's glue. In headless Chrome, hot-seat play, a game against the computer
and the analysis loaded no network file; *Host online* loaded it and showed the invitation with
its QR code in about 2 s; a second tab on the join link joined through iroh's public relays in
about 1 s, and a move of each side reached the other.

A review found three things, all fixed here. The architecture document and this entry named
"Connecting to the host…" for a join link waiting for the module; the page shows "Joining…" until
`NetGuest.join` resolves. A comment in `qr.ts` still had the QR code coming from the engine. And
since the network's files are named by their hash, a tab opened before a deploy that changed them
could no longer host or join, and showed the browser's raw "Failed to fetch dynamically imported
module" each time it tried. A failed load is now its own failure, `notLoaded`, whose words ask
the player to check the connection or reload the page (trying again helps when the page was
offline, only a reload after a deploy); `network.test.ts` checks it, and the memoised load
(`loadOnce`, a property test over random sequences of failed loads). The page does not reload by
itself: a file missing from the deploy itself would make it reload forever. The workers of the
computer and the analysis, also loaded from hashed files on demand, still fail after such a
deploy with their fault's text (left open).
