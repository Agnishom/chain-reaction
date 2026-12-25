# Splitting the WebAssembly in two: design

As decided with the owner on 2026-12-24 ([entry](../../devlog/entries/2026-12-24-wasm-split.md)).
The built app was 6.7 MB raw (1.94 MB gzip, 1.31 MB brotli), and 96% of it was one `.wasm` file,
mostly iroh and its TLS and relay code, which hot-seat and computer games never use.

## Decisions

- **The owner:** split the WebAssembly in two, so that only online play loads the networking.
- **The lead's calls:**
  - **Two crates, two modules.** `crates/wasm` keeps the engine, the AI and the analysis (the
    game, the computer, the study). A new `crates/wasm-net` holds the online bindings (iroh, the
    protocol's host and guest) and depends on the protocol crate as now. Each is built by
    wasm-bindgen into its own module with its own typed bindings.
  - **Loaded on demand.** The page loads the small module at start. The network module is
    loaded with a dynamic `import()` the first time it is needed: *Host online*, or opening a
    join link (which loads it at once). While it loads, the lobby shows that it is connecting.
  - **No Rust values cross between the modules.** They exchange the same serialized interface
    data (setups, records, views) the page already uses, so each module validates what it gets.
    The network module carries its own copy of the engine, which is small.
  - **A size budget.** A flake check fails if the small module grows past a set size (set once
    measured, with headroom), so the split cannot quietly erode.
  - The architecture document and the build (`scripts/build-wasm`, the flake, Vite) are updated
    to match; Vite emits the network module as a separate chunk.
  - **Strip the debug names** (2026-12-24): the release WebAssembly carried a 1.7 MB "name"
    section that only debuggers use (6.45 → 4.74 MB raw, 1.25 → 1.13 MB brotli, measured). Both
    modules are built without it.

## As built (2026-12-24)

What the build decided within the calls above ([entry](../../devlog/entries/2026-12-24-wasm-split-built.md)):

- **A third crate, without bindings.** The types the two modules share (setups, boards, views,
  moves and their errors) are in `crates/wasm-interface`, which both compile in; the computer's
  and the analysis's types stay in `crates/wasm`, online play's go to `crates/wasm-net`. Either
  module depending on the other's crate would have linked its exported bindings, and so its code,
  into both. The shared types are declared in both `.d.ts` files, which TypeScript, being
  structural, takes as one.
- **The QR code goes with the network.** Only a host shows it, and the `qrcode` crate was 6% of
  the small module (32 KB raw, 15 KB gzip). The code is computed once when the game is opened, and
  the hosting mode carries it.
- **A join link fetches the network's module at once,** alongside the engine's, rather than after
  it: the guest's page needs both before it can show the game.
- **Built one by one.** `scripts/build-wasm` runs cargo once per module, so that the features
  the network's dependencies turn on in shared crates do not reach the small module.
- **The budget is on the raw size** of the engine's `.wasm`, 640,000 bytes against 508,030
  measured (26% headroom, for the analysis work queued next), checked by the flake's
  `wasm-budget`.
- **A failed load asks for a reload.** The network's files are named by their hash, and a deploy
  replaces the whole site, so a tab loaded before a deploy that changed them cannot fetch them.
  The failure (`notLoaded`) says to check the connection or reload the page; it is not kept, so
  trying again works once a page that was offline is back. The page does not reload by itself:
  a file missing from the deploy itself would make it reload forever, and a player choosing a
  game should not lose the page under them. With the service worker (2026-12-25), the bindings'
  chunk is precached with its build and the `.wasm` stored once fetched, and a reload alone no
  longer reaches the new build: see [mobile-pwa](mobile-pwa.md#as-built-2026-12-25).

## A progress bar for the network's module (2026-12-24)

- **The owner:** show a loading bar while *Host online* (or a join link) downloads the network's
  module, the large part of the download (about 4.8 MB raw, ~1.6 MB as GitHub Pages sends it).
- **The lead's calls:**
  - The page fetches the network's `.wasm` itself, counting bytes as they arrive, and hands the
    bytes to the module's init (`initNet({ module_or_path })`).
  - The total comes from the build, not from `Content-Length`: a compressed response's header
    gives the compressed size while the stream yields uncompressed bytes. The build records the
    file's raw size where the page can read it; a mismatch (or no total) falls back to an
    indeterminate bar, never a wrong percentage.
  - A slim bar under "Opening the game…" or "Joining…", with its value for screen readers
    (`role="progressbar"`) and a "slow connection" note if no bytes arrive for a while. A module
    already loaded or cached shows no bar, so nothing flashes.
  - A head start: the download begins when the pointer rests on, or focus reaches, *Host online*
    (owner said "queue it" without choosing; easy to drop). A hot-seat visit that never goes near
    the button still downloads nothing.
  - A failed or aborted download stays the existing `notLoaded` failure, and the next attempt
    starts over.
- **As built (2026-12-25)** ([entry](../../devlog/entries/2026-12-25-net-load-progress.md)):
  - **The size is recorded by scripts/build-wasm,** as a JSON file beside each module, rather
    than read by `vite.config.ts` at build time: reading it there needs Node's types, which the web
    project does not have, and adding them means a networked `npm install`.
  - **The bindings still compile the module as it streams in.** The tracker wraps the response's
    body in a counting stream and returns a new response with the same headers, which the
    bindings' init takes as it would a fetch.
  - **One download shown at a time.** If a second download is followed while the first one is
    still running, only the second drives the bar. `loadOnce` makes that rare anyway.
  - **Stalled after 5 s** without a byte; **shown after 300 ms**, by a CSS animation of the bar's
    visibility, which also keeps it from screen readers until then.
