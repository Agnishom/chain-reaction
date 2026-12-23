<!-- Design study of 2026-12-23 for the hot-seat slice, written by an agent before the owner's decisions. Superseded where it conflicts with devlog/entries/2026-12-23-endless-rule-and-hotseat-decisions.md: the mover wins a never-ending stabilization (no loop detection, no draws on loops), and the engine stops when the board is stable or every vertex has fired. -->

# Design: hot-seat web UI (items board-ui and play-hotseat)

This is a design only. No repository file was changed. Everything was read from the repository (preamble, glossary, rules decisions, items, `crates/*`, `web/*`, `flake.nix`).

## 0. What the UI needs from engine-rules

The UI holds no game logic, so it relies on this wasm interface. Its TS types should be generated, with **tsify** (serde) on the Rust types, and kept fresh by a staleness check.

```ts
type Player = number & { readonly __brand: "Player" };   // 0..L-1
type Vertex = number & { readonly __brand: "Vertex" };   // row-major index on a grid
type Site   = { kind: "empty" } | { kind: "owned"; owner: Player; chips: number };
type Board  = { rows: number; cols: number; thresholds: readonly number[]; sites: readonly Site[] };
type Wave   = { fired: readonly Vertex[]; captured: readonly Vertex[]; after: Board };
type Stabilization =
  | { kind: "stable";  waves: readonly Wave[] }
  | { kind: "endless"; waves: readonly Wave[]; loopFrom: number };   // waves[loopFrom..] repeats
type MoveReport = { mover: Player; placed: Vertex; before: Board; stabilization: Stabilization;
                    skipped: readonly Player[]; status: Status };
type Status  = { kind: "toMove"; player: Player } | { kind: "over"; outcome: Outcome };
type Outcome = { kind: "win"; player: Player; reason: "mostChips" | "endless" } | { kind: "draw" };
// Game: new(setup) · board() · status() · playable(v) / playableSet() · play(v): Result<MoveReport, IllegalMove>
```

- **A wave** is parallel firing: every vertex that is unstable at the start of the wave fires once. This is a legitimate firing order: a vertex only gains chips while other vertices fire, so any order within a wave is valid. Because the order is fixed and deterministic, "endless" is honest: the engine detects a repeated (configuration, owners) state, and the finite state space guarantees it finds one. Engine proptests should check the trace's laws:
  - `fired` of wave k is exactly the set of unstable vertices of `after` of wave k−1;
  - `captured` is contained in the neighbours of `fired` and had another owner;
  - the last `after` of a `stable` trace is stable;
  - the total number of chips is conserved.
- **`after` snapshots** make the trace redundant (the boards are small), which keeps replay and explainers trivial.
- **`Outcome` keeps `draw`**: the rules allow it, and the theorem that rules it out is not yet proved.

## 1. Structure (Svelte 5 runes, strict TS)

```
web/src/lib/
  engine.ts          only importer of wasm; re-exports generated types; Setup parsing (parse, don't validate)
  players.ts         Player → {colour token, glyph, aria name}; one table, [tag:player-palette]
  timeline.ts        pure: MoveReport → Frame[] (board + fired/captured/placed + duration), with the cap (§5)
  playback.svelte.ts Playback: $state frame index; play(frames): Promise<void>, skip(), replay()
  moves.ts           type MoveSource = (view: GameView, signal: AbortSignal) => Promise<Vertex>; localSource()
  match.svelte.ts    Match: owns Game, seats: MoveSource[], playback; loop: await seat → play → await playback
  board/BoardView.svelte   presentational: {frame, playable: ReadonlySet<Vertex>, ghost?: Player, onpick?}
  board/Cell.svelte        slots, chips and transient fire/capture marks
  Glyph.svelte             SVG shape per player (used in cells and the scoreboard)
  Scoreboard.svelte        one pill per player: glyph + chip count; current one raised; winner crowned
  Toolbar.svelte           New game · Setup popover · Replay · Skip (icon buttons with tooltips)
  GameOver.svelte          banner over the board
App.svelte            hot-seat page: Match with L local seats
```

- **BoardView knows no engine and no turns.** It renders a `Frame` and calls `onpick(v)` for playable cells. The network and algorithm modes reuse it with other seats; explainers feed it frames directly, from `timeline.ts`.
- **The source-of-moves abstraction** is the `MoveSource` function type, with one implementation (`localSource`) for now. The algorithm seat (Worker) and the network seat each become a new function, and `Match` stays unchanged. I chose a function type rather than a class hierarchy because nothing else is shared.
- **Phase** is a discriminated union: `{awaiting: player} | {animating} | {over: outcome}`, matched with an exhaustive `switch` and no `default`.

## 2. A cell

- **Slots and chips.** A cell shows `threshold − 1` faint hollow slots: corner 1, edge 2, interior 3. These are the most chips a stable cell can hold, so the threshold is readable without numbers. Chips fill the slots, drawn in the owner's **glyph** and colour. Layouts: 1 = centre, 2 = diagonal, 3 = triangle.
- **One below threshold** means every slot is filled (no hollow ring left). The cell also gets a thicker border in the owner's colour, plus a slow 2px jitter that is removed under reduced motion. "Full" is therefore shown by shape and border, not only by motion.
- **Owned cells** get a light tint of the owner's colour (about 12% light, 18% dark). Empty cells are neutral.
- **More chips than slots** only happens mid-animation, when a cell is unstable. The cell then shows a numeral in the glyph's colour inside a burst outline.
- **The last move** keeps a small ring on the placed cell until the next move, so the next player sees what happened.
- **Playable cells** get a pointer cursor, and on hover or focus a 40%-opacity ghost chip of the current player. Unplayable cells get `cursor: not-allowed`, no hover and `aria-disabled`.
- **Board frame.** The board's outline takes the current player's colour.

## 3. Players: palette and glyphs

These are the Okabe–Ito colours (safe for colour-blind players), each paired with a shape so that colour is never the only cue. Shapes are filled SVG, and readable at 10px.

| # | Colour (dark theme) | Light-theme variant | Glyph |
|---|---|---|---|
| 1 | vermilion `#E3702B` | `#C65400` | circle |
| 2 | blue `#3D9BE0` | `#0072B2` | square |
| 3 | bluish green `#1FB58A` | `#00845F` | triangle |
| 4 | reddish purple `#D88BB5` | `#B0568A` | diamond |
| 5 | orange `#F0B23A` | `#A86F00` | plus |
| 6 | sky blue `#7CC8F2` | `#2C7FB0` | star |

- The colours are CSS custom properties on `:root`, overridden under `prefers-color-scheme: dark`, which extends the existing `app.css`.
- The light-theme variants are darkened to reach at least 3:1 against cell backgrounds.
- The aria name is colour + shape (for example "vermilion circle").
- **Maximum 6 players**, the limit of shapes that stay distinguishable.

## 4. Status, setup, input

- **Opening the page starts a game at once** with the defaults: **9×6 grid, 2 players**. That is zero clicks.
- **Scoreboard (top):** one pill per player, showing glyph and chip count. Counts come from the *displayed* frame, so they change wave by wave. The current player's pill is raised and outlined, with `aria-current`. A skipped player's pill briefly shows a skip icon. The winner's pill gets a crown.
- **Toolbar:**
  - **New game** (↻) restarts with the current setup.
  - **Setup** (sliders icon) opens a popover with steppers for players (2–6), rows (2–12) and cols (2–12), and a "New game" button. Changing the setup never discards a game in progress silently.
  - **Replay** (⟲) replays the last move's waves, from `before`.
  - **Skip** (⏭, and the Escape key) is shown only while a move is animating.
- **The setup lives in the URL query** (`?rows=9&cols=6&players=3`). It is parsed once in `engine.ts`, and anything invalid falls back to the defaults. This makes positions reproducible for browser checks. I'd skip localStorage.
- **During animation** the board is not playable. A click or tap on it, or Escape, skips to the end.
- **Live region:** an `aria-live="polite"` region announces "blue square to move", skips and the result. This is status for screen readers, not instruction text.
- **Keyboard:** the board is `role="grid"`, its rows are `role="row"`, and each cell is a `<button role="gridcell">` with roving tabindex.
  - Arrow keys move focus; Home/End go to the ends of the row; Ctrl+Home/End go to the corners.
  - Enter or Space plays, through the native button click.
  - Focus stays where it was after a move.
  - Each cell has an aria-label such as "row 3, column 4, 2 of 4, blue square", or "empty".
- **Touch:** `touch-action: manipulation`.
- **Phone width:**
  - The board width is `min(100vw − 32px, height budget)`, with `grid-template-columns: repeat(cols, 1fr)` and square cells.
  - 6 columns at 375px gives about 54px cells, above the 44px touch target. 12 columns gives about 27px, which is acceptable as an opt-in.
  - The scoreboard wraps.
- **Game over:** a banner over the board, which stays visible. It shows the winner's glyph and colour with "wins", or "Draw". An endless reaction adds an ∞ icon with the tooltip "endless reaction". The banner has New game (focused) and Replay.

## 5. Animation

- **Frames.** Each wave becomes one frame. Its duration is split 40% firing (the cell flashes and an expanding ring in the mover's colour), 40% travel (a dot slides from each firing cell to each neighbour by a CSS transform; this is a stretch goal within the slice) and 20% arrival (counts update, and captured cells get a 2-step outline flash in the new colour).
- **Timing (pure, in `timeline.ts`):**
  - wave *i* lasts `max(60, 300·0.85^i)` ms;
  - the placement frame lasts 150 ms;
  - **hard cap 5 s per move**, after which playback snaps to the final board.
  - The first waves, where the eye is, stay slow; long cascades speed up. The ramp alone sums to about 2 s, leaving about 50 fast waves before the cap.
- **Endless reactions** play the prefix plus one loop period (`waves[0 .. loopFrom + period]`), still under the cap. They then stop on the last frame and show the game-over banner. The loop never plays forever.
- **Reduced motion** (`prefers-reduced-motion: reduce`): no travel, scaling or jitter. Each wave is an instant state change with static outlines (firing: dashed outline; captured: solid outline), held 400 ms per wave, with the same cap. Skip and Replay work the same way.
- **Implementation:** a CSS keyframe per mark, keyed by frame index. Playback is driven by `setTimeout` with an `AbortController`, which Skip and New game abort.

## 6. Testing and checking in the browser

- **Already in the flake:** `svelte-check --fail-on-warnings`, ESLint and Prettier (`checks.web-lint`).
- **Add vitest and fast-check** (new devDependencies, vendored through `importNpmLock`), plus a `checks.web-test` that runs `vitest run`. Only pure TS gets tests, and only where reasoning could go wrong:
  - **`timeline`:** total duration ≤ cap; the final frame always equals the engine's final board, even when capped; an endless trace yields at most loop period + prefix frames; reduced motion keeps the same frame set.
  - **Setup parsing:** round-trips; anything invalid becomes the defaults; rows·cols ≥ 2.
  - **Roving focus:** focus stays in bounds; opposite arrows are inverses away from the edges.
  - **`Match` with a fake engine and scripted `MoveSource`s:** turns follow `status`, a skip never asks a skipped seat, and abort on New game leaves no pending promise.
- **No component DOM tests in the slice.**
- **The trace laws (§0) are tested in Rust,** where the logic lives.
- **Browser check** (each change; screenshots never committed):
  1. Run `npm run dev` in `nix develop`, or `nix run` for the built app.
  2. In Chrome, play a 3×3, 3-player game from the URL until the end.
  3. Check at 375px width, in dark and light schemes, keyboard only, and with reduced motion emulated.
  4. Check Skip and Replay, and that the console has no errors.
- **Playwright e2e:** later, if the manual checks start to drift.

## 7. Order of work

1. engine-rules, with the wasm/tsify interface of §0.
2. `timeline` and `playback`, with tests.
3. BoardView, Cell and Glyph.
4. Match and App.
5. Scoreboard, toolbar and game over.
6. A pass for theme, phone width and keyboard.
7. A devlog entry, and the board-ui and play-hotseat items marked done.

## Open questions for the owner

1. **Waves = parallel firing.** The order of firing is your open question (item firing-order). Do you accept this order (all unstable vertices fire at once, one wave at a time) for the engine and the animation in the meantime? I recommend it: it is a valid order, deterministic, and makes "endless" detectable by finding a repeated state.
2. **Early end before its theorem.** Without it, once one player owns every vertex the others are skipped, and that player must keep clicking until an endless reaction. That can be about 100 clicks on 9×6. Should the slice end the game early now, with engine-early-end done ahead of thm-early-end and flagged as unproved? Or should it play the tail honestly?
3. **Defaults and limits:** 9×6, 2 players, at most 6 players, rows and cols 2–12. Do you agree?
4. **Undo in hot-seat** (easy, since a game is its setup and its history)? I recommend leaving it out of the slice.
5. **New devDependencies:** vitest and fast-check, and tsify on the Rust side. May I add them?