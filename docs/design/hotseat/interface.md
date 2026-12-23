<!-- Design study of 2026-12-23 for the hot-seat slice, written by an agent before the owner's decisions. Superseded where it conflicts with devlog/entries/2026-12-23-endless-rule-and-hotseat-decisions.md: the mover wins a never-ending stabilization (no loop detection, no draws on loops), and the engine stops when the board is stable or every vertex has fired. -->

# Design: the WebAssembly interface and its TypeScript side (hot-seat slice)

Scope: items `engine-rules` (only the boundary it must offer), `board-ui` and `play-hotseat`. No repository files were edited. One limitation: I did not check crates.io, because the preamble forbids web access unless the owner allows it. The crate versions below come from what I know and must be confirmed when `Cargo.lock` is updated.

## 1. Binding technology: tsify for the data, one wasm-bindgen class for the game

**Recommendation:** one opaque wasm-bindgen class, `Game`, holds the engine state. Every value it takes or returns is a plain-data type that derives `serde` and `tsify`.

- **tsify.** tsify-next was merged back into the original `tsify` crate as 0.5.x (madonoharu/tsify, 2025), and tsify-next is now deprecated. Use `tsify = { version = "0.5", default-features = false, features = ["js"] }`.
  - The `js` feature goes through `serde-wasm-bindgen` (0.6.x). The default `json` feature would pull in serde_json and gloo-utils.
  - Both crates depend on `wasm-bindgen ^0.2`, so they work with the pinned `=0.2.130`. `serde-wasm-bindgen` also pulls in `js-sys`, which pins wasm-bindgen exactly. Cargo's resolver picks the `js-sys` 0.3.x that matches 0.2.130, with no manual pinning.
  - `#[tsify(into_wasm_abi, from_wasm_abi)]` writes the TypeScript into wasm-bindgen's own `.d.ts`, so the method signatures are typed too (`play(vertex: Vertex): PlayResult`, not `any`).
  - `#[serde(tag = "kind", rename_all = "camelCase")]` on enums with struct variants gives discriminated unions directly.
- **Plain wasm-bindgen classes are rejected for data.** They can export only C-like enums, so `Outcome`, `Content` and `PlayResult` cannot be expressed. Each would become flags, optional getters and per-object heap handles that need `free()`. Use a class only for the one stateful handle.
- **ts-rs is rejected.** It generates `.ts` files in a separate `cargo test` export step. The wasm-bindgen signatures would still say `JsValue`/`any`, so every call site would need an unchecked cast between the function and its type. That cast is the gap the "generated types" rule exists to close.

**Rules for the interface types** (they avoid known tsify / serde-wasm-bindgen mismatches):
- No `Option` fields. tsify writes `T | null`, but serde-wasm-bindgen sends `undefined` by default. Express absence with tagged enums instead, which the preamble prefers anyway.
- No maps. serde-wasm-bindgen turns them into a JS `Map`. Use `Vec`.
- Indices are `u32`, not `u64` (a `u64` becomes a `BigInt`).
- Enum variants are struct variants, with single-word field names. This avoids depending on `rename_all_fields` support, which needs checking.

**Where the types live:** in `crates/wasm/src/interface.rs`, not in the engine. The engine keeps no serde or tsify dependency and its own types (private fields, smart constructors, generic over `Graph`). Conversions from engine types to interface types are total `From` impls that list every variant, so a new engine variant is a compile error in the wasm crate. Tag the module `[tag:wasm-interface]`. Whether the network protocol later wants serde in the engine can be decided in `network-protocol`.

**How parsing splits:**
- *Structural errors* (a non-number, a negative value, a missing field) are rejected by serde in `from_wasm_abi`, which throws. Typed TypeScript cannot produce them, so throwing is acceptable.
- *Semantic errors* (no such vertex, owned by another player, game over, bad setup) are found once by the engine when it turns the raw value into engine types. They come back as union values, never as exceptions. TypeScript `catch` only sees `unknown`, so exceptions would force casts.

## 2. Exported API (Rust)

```rust
#[wasm_bindgen] pub struct Game(engine::Game<Grid>);   // wraps an immutable engine value; `play` replaces it
#[wasm_bindgen] impl Game {
    #[wasm_bindgen(constructor)] pub fn new() -> Game;            // default setup: one click to a game
    pub fn restart(&mut self, setup: SetupRequest) -> StartResult;
    pub fn view(&self) -> GameView;
    pub fn play(&mut self, vertex: Vertex) -> PlayResult;
}
```

- **No fallible constructor.** wasm-bindgen can neither throw a typed error from a constructor nor return a union that contains a class handle. A fallible `restart` returning data avoids both problems.
- **A handle rather than stateless `replay(setup, history)`.** The handle parses once and keeps typed state in Rust, and it is the shape the AI search will need. A history and undo can be added later without changing the shape.

## 3. TypeScript types the UI sees (generated)

```ts
type Player = number;                 // 0 .. players-1 (newtype in Rust)
type Vertex = number;                 // index into GameView.board
interface SetupRequest { rows: number; cols: number; players: number }
type SetupError = { kind: "tooFewVertices" } | { kind: "tooFewPlayers" } | { kind: "tooManyPlayers" };
type StartResult = { kind: "started"; view: GameView } | { kind: "rejected"; reason: SetupError };

interface GameView {
  rows: number; cols: number;
  board: VertexView[];                // static facts and current contents
  players: PlayerView[];              // status at a glance
  status: Status;
}
interface VertexView { vertex: Vertex; row: number; col: number; threshold: number; content: Content }
interface PlayerView { player: Player; chips: number }
type Content = { kind: "empty" } | { kind: "owned"; owner: Player; chips: number };   // chips ≥ 1
type Status  = { kind: "toMove"; player: Player; legal: Vertex[] } | { kind: "over"; outcome: Outcome };
type Outcome = { kind: "win"; player: Player } | { kind: "draw" };   // "draw" stays until thm-no-draws justifies removing it

type PlayResult = { kind: "played"; report: MoveReport } | { kind: "rejected"; reason: MoveError };
type MoveError  = { kind: "gameOver" } | { kind: "noSuchVertex" } | { kind: "ownedByOther"; owner: Player };

interface MoveReport {
  mover: Player; vertex: Vertex;
  placed: Content[];                  // contents after adding the chip, before any firing
  waves: Wave[];
  end: { kind: "stable" } | { kind: "neverEnds" };   // see open question 2
  skipped: Player[];                  // players skipped before the next turn
  view: GameView;                     // the state after the move
}
interface Wave { fired: Vertex[]; captured: Vertex[]; contents: Content[] }   // contents after this wave
```

What this means for the UI:
- **Full contents after every wave.** The UI animates by rendering `placed`, then each `wave.contents`, highlighting `fired` and `captured`. Replay is re-rendering and skip jumps to `view`. The UI never applies a change itself, which would be game logic. Reports stay small (54 cells × tens of waves).
- **Position and threshold come from the engine.** `row` and `col` go straight into CSS grid placement, so the UI does no index arithmetic, and the UI draws a vertex's chips against its `threshold`. Legal moves are `Set<Vertex>` lookups from `status.legal`.
- **Display-only data is the UI's.** Player names, colours and shapes belong to the UI. The engine knows only `Player` indices.
- **A thin facade, `web/src/lib/engine.ts`.** It initialises the module and re-exports the class and types, with no logic and no casts. It is the only importer of `lib/wasm`, which makes a later move to a worker local. Its `DeepReadonly` alias over the views covers what tsify does not do (it emits no `readonly`).

## 4. Generated `.d.ts`: built, not committed

Currently `web/src/lib/wasm/` is in `.gitignore` and `.prettierignore` and ignored by ESLint. The flake builds it (`engine-wasm` runs `scripts/build-wasm`) and copies it in through `webDerivation.preBuild`, before `svelte-check` runs in `checks.web-lint` and `checks.web`.

**Recommendation: keep it built.** The gate can then never see stale types. Every `nix flake check` regenerates the `.d.ts` from the Rust types and type-checks the UI against it, so any drift between Rust and UI fails `web-lint`. That meets "a check fails when stale" by construction, with one source of truth.

- **Local dev:** add `"predev": "npm run wasm"` to `web/package.json`. Don't hook it into `check`, because the Nix sandbox has no cargo at that step.
- **The cost:** interface changes do not show up as diffs in review. See open question 3.

## 5. Nix and dependencies

- **New crates:** `serde` (already in the workspace), `tsify`, and transitively `serde-wasm-bindgen`, `js-sys` and `tsify-macros`. All are registry crates with checksums in `Cargo.lock`, so `importCargoLock` needs no `outputHashes`. Only git dependencies would need them.
- **Updating `Cargo.lock`** needs one online `cargo update -p chain-reaction-wasm` (or a build) in `nix develop`. That is a crates.io fetch outside Nix, so it needs the owner's approval.
- **Nothing else changes:** `flake.nix`, the npm lockfile, the wasm-bindgen CLI pin and the `[ref:wasm-bindgen-version]` link all stay as they are.
- **Tests:** the wasm crate also builds as an `rlib`, so its conversions run under native `cargo test`. Worthwhile properties: the last wave's `contents` equals `report.view`'s contents, and a vertex in `legal` never comes back `rejected`. Engine logic tests stay in the engine.

## 6. Web Worker: not yet

Not for hot-seat. A move on a 9×6 board takes well under a millisecond, and a synchronous API keeps the Svelte code simple. The interface is ready for a worker anyway: every input and output is plain, structured-clone data, and the `engine.ts` facade is the single place to make async.

Do the move in `play-vs-algorithm`. Run the search in the worker and ideally the whole engine with it, behind the same types, with a small message union (generated by tsify as well).

Revisit sooner only if detecting never-ending stabilizations (open question 2) turns out slow on large boards.

## Open questions for the owner

1. **Firing order behind "waves".** The report needs a deterministic order. I recommend *synchronous waves*: all unstable vertices fire together, which also matches how the animation should look. Adopting it fixes a firing order, while the `firing-order` item leaves that open. Is synchronous firing acceptable as the engine's order for now, without settling the question?
2. **Never-ending stabilizations in this slice.** The early end (`engine-early-end`) is blocked on the theorems. I recommend honest detection with no theorem needed: with a deterministic order, a stabilization is a function iterated on a finite state space, so it either becomes stable or enters a cycle.
   - Cycle detection (Brent's algorithm) finds the cycle, and the owners along it decide the outcome under the rules (win or draw).
   - The report shows the waves up to the point the cycle is detected.
   - The alternative is to adopt the early end ahead of its proof.
3. **Generated `.d.ts`: built only (recommended), or also committed?** A committed snapshot plus a `diff` check in `nix flake check` makes interface changes visible in review, at the cost of a second copy. Does "a check fails when stale" require a committed file?
4. **Approve the one-time crates.io fetch** to add tsify and serde-wasm-bindgen to `Cargo.lock`.
5. **Setup bounds and defaults.** Minimum players: 2, or is 1 allowed? Is there a maximum (limited only by how many distinguishable colour and shape pairs the UI has)? Is the default 9×6 with 2 players? The engine rejects only what the rules forbid; the UI picks the ranges its controls offer.
