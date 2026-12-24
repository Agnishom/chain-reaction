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
