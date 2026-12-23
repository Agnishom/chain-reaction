<!-- Design study of 2026-12-23 for the hot-seat slice, written by an agent before the owner's decisions. Superseded where it conflicts with devlog/entries/2026-12-23-endless-rule-and-hotseat-decisions.md: the mover wins a never-ending stabilization (no loop detection, no draws on loops), and the engine stops when the board is stable or every vertex has fired. -->

# Design: engine rules for the hot-seat slice (engine-rules → board-ui → play-hotseat)


## 0. A finding that changes the rules and the theory

**There are endless stabilizations at N = 2m − n, and empty vertices recur inside them.** Two examples:
- **2×2 grid** (a 4-cycle a–b–c–d; m = n = 4, so 2m − n = 4). This position is reachable: P1 plays a, P2 plays b, P1 plays d, then P1 plays a. That gives (a,b,c,d) = (2,1,0,1). The waves then run (0,2,0,2) → (2,0,2,0) → (0,2,0,2) → … with period 2.
- **Triangle.** (2,1,0) → (0,2,1) → (1,0,2) → (2,1,0) → …

Consequences:
1. **The turn bound cannot detect endless stabilizations.** It only catches N > 2m − n, and both loops above have N = 2m − n. Exact loop detection is needed.
2. **The literal rule gives a draw here.** In every state of these loops some vertex is empty, so "every vertex has the same owner" never holds. If the rule means "every chip has one owner", P1 wins. This is open question 1.
3. **Points 5, 6 and 8 of `devlog/entries/2026-12-23-rules-decisions.md` have a gap.** They assume a vertex stays red once it is red. But a vertex that fires with exactly deg v chips becomes empty.
   - Point 8 ("the early end makes every stabilization finite") is false: in the loops above, no state has every vertex owned.
   - So `thm-no-draws`, `thm-early-end` and `engine-early-end` need restating.
   - Even once those theorems are proved, the engine cannot use the early end in place of loop detection.
   - The text of item `engine-rules` ("for instance with the turn bound") should change too.

## 1. Recommended decisions

- **Order of firing: waves.**
  - A wave is the set of vertices that are unstable when the wave starts. Each fires once, one after another in `Vertex: Ord` order, and each chip carries the owner of the vertex that fired it.
  - This is a legal sequential order: a vertex that is unstable at the start of a wave only gains chips until it fires.
  - It follows the rules exactly, does not rely on thm 3 (no clash of colours inside a wave), and is deterministic.
  - The chip counts are exactly those of the parallel chip-firing game.
  - Whether the result depends on the order is tested, not assumed (§6).
- **Exact loop detection, using Brent's algorithm on the wave map.**
  - The wave map is a deterministic function on a finite set: n, N and L are fixed during a stabilization. By the pigeonhole principle every orbit is eventually periodic.
  - A stable configuration is a fixed point at which nothing fires. So stabilization is a total function, and no unproven theorem is used.
  - No "fuel" parameter, because termination is guaranteed. Instead we measure the longest tail μ and period λ seen in random games.
  - The rejected alternatives:
    - The turn bound is incomplete (§0).
    - A firing bound would only be honest with a proof. Tardos (1988) shows that a chip-firing game that terminates does so within O(n⁴) firings (recalled from memory, to verify). It can serve as a test oracle and as an input to the `firing-bound` item, not as the detector.
    - The early end is not a rule, and it is not enough anyway (§0).
- **Configurations are sparse and generic over `Graph`: `BTreeMap<V, Stack>`, with an empty vertex absent from the map.**
  - An owner without chips, or chips without an owner, cannot be represented.
  - Lookups return `Option`, so there is no indexing and no lint allowance.
  - `Eq`, `Ord` and `Hash` are derived, which cycle detection needs, and iteration order is deterministic.
  - A dense `VertexId` representation would need either a local `indexing_slicing` allowance or branded indices. Defer it until the AI needs the speed. It would then go behind the same interface, benchmarked and tested against this version as the reference, as the preamble asks.
- **Turn order and skipping are implemented honestly.** The next player is the first one, in turn order after the mover, who has a legal move. If nobody has one, the game ends with `End::NoOneCanPlace`, even though thm 1 says this cannot happen.

## 2. Extending `Graph`, plus two new graph types

```rust
pub trait Graph {
    type Vertex: Copy + Ord + Debug;             // was Copy + Eq; Cell already derives these
    fn vertices(&self) -> impl Iterator<Item = Self::Vertex>;
    fn neighbours(&self, v: Self::Vertex) -> impl Iterator<Item = Self::Vertex>;
    fn degree(&self, v: Self::Vertex) -> usize { self.neighbours(v).count() }
    /// Law: contains(v) ⇔ vertices().any(|u| u == v).
    fn contains(&self, v: Self::Vertex) -> bool { self.vertices().any(|u| u == v) }
}
```

- `contains` is needed because nothing stops a `Cell` made by a 9×9 grid from being used on a 3×3 grid. Without it, a vertex missing from the map would be treated as an empty vertex.
- `Grid` overrides `contains` with a bounds check.

```rust
/// An arbitrary graph on vertices 0..n (item engine-rules says "arbitrary connected graphs";
/// also the generator for property tests).
pub struct AdjacencyGraph { neighbours: Vec<BTreeSet<usize>> }
pub enum EdgeError { SelfLoop(usize), OutOfRange(usize) }
impl AdjacencyGraph { pub fn new(n: usize, edges: impl IntoIterator<Item=(usize,usize)>) -> Result<Self, EdgeError>; }

/// Parse, don't validate: the rules' side conditions on the graph, established once.
pub struct ConnectedGraph<G>(G);
pub enum GraphError { TooFewVertices, Disconnected }
impl<G: Graph> ConnectedGraph<G> {
    pub fn new(g: G) -> Result<Self, GraphError>;   // breadth-first search by iterators
    pub fn graph(&self) -> &G;
}
```

## 3. Module layout and signatures (`crates/engine/src/`)

- **`graph.rs`**: `Graph`, `Grid`, `Cell`, `AdjacencyGraph`, `ConnectedGraph`.
- **`player.rs`**:
  ```rust
  pub struct Players(u8);                       // L ≥ 2
  pub enum PlayersError { TooFew }              // + TooMany if the owner sets a cap
  pub struct Player(u8);                        // only Players creates one
  impl Players {
      pub fn new(count: u8) -> Result<Self, PlayersError>;
      pub fn count(self) -> u8;
      pub fn first(self) -> Player;
      pub fn player(self, index: u8) -> Option<Player>;   // the boundary's parser
      pub fn all(self) -> impl Iterator<Item = Player>;
      pub fn after(self, p: Player) -> impl Iterator<Item = Player>; // the others in turn order, then p
  }
  ```
- **`configuration.rs`**:
  ```rust
  pub struct Chips(NonZeroU32);   // saturating_add; N = number of moves, so saturation is unreachable
  pub struct Stack { pub owner: Player, pub chips: Chips }
  pub struct Configuration<V> { stacks: BTreeMap<V, Stack> }   // derive Clone, Eq, Ord, Hash
  impl<V: Copy + Ord> Configuration<V> {
      pub fn stack(&self, v: V) -> Option<Stack>;
      pub fn stacks(&self) -> impl Iterator<Item = (V, Stack)> + '_;
      pub fn total(&self) -> u32;                           // N
      pub fn chips_of(&self, p: Player) -> u32;             // the status bar
      pub fn unstable<'a, G: Graph<Vertex = V>>(&'a self, g: &'a G) -> impl Iterator<Item = V> + 'a;
      pub(crate) fn fire<G: Graph<Vertex = V>>(self, g: &G, v: V) -> Self; // owned, mutated locally: a pure interface
  }
  /// Typestate: no vertex is unstable. Only Stable::empty and stabilization create one.
  pub struct Stable<V>(Configuration<V>);
  impl<V: Copy + Ord> Stable<V> {
      pub fn empty() -> Self;
      pub fn configuration(&self) -> &Configuration<V>;
      pub fn legal_moves<'a, G: Graph<Vertex = V>>(&'a self, g: &'a G, p: Player) -> impl Iterator<Item = V> + 'a;
      pub fn add_chip<G: Graph<Vertex = V>>(&self, g: &G, p: Player, v: V) -> Result<Placed<V>, MoveError>;
  }
  /// Typestate: just after adding a chip, before stabilizing.
  pub struct Placed<V> { mover: Player, at: V, configuration: Configuration<V> }
  ```
- **`cycle.rs`**: generic, so it can be tested apart from the rules.
  ```rust
  /// The shape of the orbit x₀, f(x₀), f²(x₀), …: `tail` steps (μ) before the cycle, which has length λ.
  pub struct Rho { pub tail: usize, pub period: NonZeroUsize }
  /// Brent's algorithm. Terminates whenever the orbit is finite (always, for a finite state set).
  /// O(1) states held at once; O(μ + λ) applications of f.
  pub fn rho<S: Eq + Clone>(x0: S, f: impl Fn(&S) -> S) -> Rho;
  ```
- **`stabilization.rs`**:
  ```rust
  pub struct Wave<V> {
      pub fired: Vec<V>,                 // ascending
      pub captured: Vec<V>,              // owner changed from one player to another
      pub after: Configuration<V>,       // chip counts and owners after the wave
  }
  pub enum Settling<V> { Stable(Stable<V>), Endless(Endless<V>) }
  pub struct Endless<V> { pub rho: Rho, pub cycle: Configuration<V>, pub verdict: Outcome }
  pub struct Reaction<G: Graph> { graph: ConnectedGraph<G>, placed: Placed<G::Vertex>, settling: Settling<G::Vertex> }
  impl<G: Graph + Clone> Reaction<G> {
      pub fn stabilize(graph: &ConnectedGraph<G>, placed: Placed<G::Vertex>) -> Self; // Brent on the wave map
      pub fn placed(&self) -> &Configuration<G::Vertex>;          // the first animation frame
      /// Lazy (`iter::successors`): the μ waves to the stable result, or μ + λ waves
      /// (the tail and one turn of the loop) for an endless reaction.
      pub fn waves(&self) -> impl Iterator<Item = Wave<G::Vertex>> + '_;
      pub fn settling(&self) -> &Settling<G::Vertex>;
  }
  ```
  - Stable versus endless is decided by whether the state on the cycle is stable. A period of 1 alone does not decide it: if every vertex holds exactly deg v chips, every vertex fires and the configuration comes back unchanged, which is endless.
  - The verdict comes from the set of owners over the λ states of the cycle: `Won(p)` if that set is {p}, otherwise `Drawn`. This follows the reading recommended in open question 1.
  - `Reaction` holds its own clone of the graph. `Grid` is `Copy`, graphs are small, and this avoids lifetime tangles.
- **`game.rs`**:
  ```rust
  pub struct Setup<G> { pub graph: ConnectedGraph<G>, pub players: Players }
  /// A game is its setup and its history; `status` is derived by replay (only `play` builds a Game).
  pub struct Game<G: Graph> { setup: Setup<G>, history: Vec<G::Vertex>, status: Status<G::Vertex> }
  pub enum Status<V> {
      ToMove { player: Player, position: Stable<V> },
      Over { outcome: Outcome, end: End, configuration: Configuration<V> },
  }
  pub enum End { Endless, NoOneCanPlace }
  pub enum Outcome { Won(Player), Drawn }
  pub enum MoveError { GameOver, NotAVertex, Occupied { owner: Player } }
  pub struct ReplayError { pub index: usize, pub error: MoveError }
  impl<G: Graph + Clone> Game<G> {
      pub fn new(setup: Setup<G>) -> Self;
      pub fn replay(setup: Setup<G>, moves: impl IntoIterator<Item = G::Vertex>) -> Result<Self, ReplayError>; // try_fold over play
      pub fn play(self, v: G::Vertex) -> Result<(Self, Reaction<G>), MoveError>;
      pub fn undo(&self) -> Option<Self>;            // replay of all moves but the last, if the owner wants undo
      pub fn setup(&self) -> &Setup<G>;
      pub fn history(&self) -> &[G::Vertex];
      pub fn status(&self) -> &Status<G::Vertex>;
  }
  ```
  - The same `Setup` + history + `replay` is what the networked game will validate.

## 4. Memory and time

- **Detection** holds two or three configurations at once and takes about μ + 2λ waves. The animation's waves are regenerated lazily in a second pass. In total that is about 2–3× the minimum work, which is negligible on boards the UI can show.
- **Storing a snapshot per wave** costs O((μ+λ)·n). A `HashMap` detector would double that. So snapshots are made only when the boundary layer materializes one move for the animation.
- **μ and λ have no useful bound.** The only general bound is the number of states, which is astronomical. From memory (to verify): parallel chip-firing has period ≤ 2 on trees (Bitar, Goles and Margenstern), but superpolynomial periods exist on some graphs (Kiwi et al., 1994). Mitigations:
  - The UI shows the tail plus one period, with skip.
  - The quick benchmark records the largest μ and λ seen on random games.
- **Replay** re-runs every stabilization, but a game has at most 2m − n + 1 moves (by thm 2 and the pigeonhole argument), so this is cheap. Only the last move of a game can be endless.

## 5. Typestate summary

`Stable` → `add_chip` → `Placed` → `Reaction::stabilize` → `Settling::{Stable, Endless}`.

- `legal_moves` exists only on `Stable`, so it never checks stability.
- `Status::ToMove` always holds a `Stable`.
- An endless game ends holding a plain `Configuration`, which is not stable.

## 6. Property tests (proptest), in priority order

The generators:
- grids up to 6×6;
- random connected `AdjacencyGraph`s: a random spanning tree plus extra edges;
- L from 2 to 4;
- random legal games as `Vec<prop::sample::Index>`, each choosing among the legal moves, so failures shrink to short games.

1. **Conservation.** Every wave keeps N fixed, and a move adds exactly 1.
2. **Only the mover's chips move** (`thm-only-mover-moves`). Every vertex that fires is owned by the mover when it fires. Every owner change is to the mover. A stack that receives nothing does not change.
3. **Order independence** (an experiment for `firing-order`). For a terminating reaction, any random legal sequential order ends in the same configuration as the waves, owners included, with the same odometer. Proptest picks the unstable vertex at each step, with a cap on firings.
   - For counts and odometer this is an expected theorem; for owners it is the open question.
   - A failure is a finding: report the shrunk position to the owner.
4. **Cycle detection.** `rho` agrees with a naive `HashMap` detector on random functions over small finite sets.
   - Endless ⇒ the state after μ + λ waves equals the state after μ, and no state on the cycle is stable.
   - Stable ⇒ no unstable vertex.
5. **End of game.**
   - No random game ever reaches `NoOneCanPlace` (thm 1).
   - Every game ends within 2m − n + 1 moves, with `End::Endless` caused by the last move (thm 2).
   - No endless reaction occurs while N < m. This is an independent check on the detector, from Björner, Lovász and Shor (recalled from memory).
   - N > 2m − n ⇒ `Endless` (pigeonhole).
6. **Replay.** `Game::replay(setup, g.history())` gives the same status as `g`.
7. **The loop verdict** (`thm-no-draws`, restated). Under the reading chosen in open question 1, an endless loop is won by the mover. Turn this on once the owner decides.
8. **Graph laws** for `AdjacencyGraph`, and the `contains` law. `ConnectedGraph` accepts a grid r×c exactly when rc ≥ 2, and rejects disjoint unions.

Not tested: stability after a move (the types guarantee it) and trivial accessors.

## 7. The boundary for the UI (crate `wasm`)

- The engine stays serde-free.
- The `wasm` crate wraps the game as `#[wasm_bindgen] pub struct HotSeat(Game<Grid>)`, with `new(rows, cols, players)`, `status()`, `play(row, col)` and `undo()`. It parses (row, col) and the player index once, through `Grid::cell` and `Players::player`.
- It returns plain data types (DTOs) with serde and `#[serde(tag = "kind")]`. Their TypeScript types are generated with `tsify` + `serde-wasm-bindgen` as discriminated unions:
  - `Status`;
  - `MoveResult { placed, waves: Wave[], settling }`;
  - `Wave { fired, captured, cells: {owner|null, chips}[] }`.
- `importCargoLock` picks up the new crates from `Cargo.lock`.

## 8. Open questions for the owner

1. **What does the loop rule mean when vertices are empty?** See the 2×2 example in §0. I recommend: "every chip on the board, in every state of the loop, belongs to one player". The literal reading makes the 2×2 game above a draw. Either way, points 5, 6 and 8 of the rules entry, and the items `thm-no-draws`, `thm-early-end` and `engine-early-end`, need revising.
2. **Waves as the engine's order of firing** (vertex order within a wave), pending the `firing-order` exploration? I recommend yes. The order-independence test will report any difference.
3. **A tie for most chips when nobody can place.** This is unreachable if thm 1 holds. I recommend `Drawn`.
4. **Hot-seat details.** I recommend:
   - unlimited undo, by replay;
   - a default of 2 players on 9×6 (the placeholder's grid);
   - at most 8 players, so that each has a distinct shape or letter.
5. **Named positions.** Should the 2×2 endless loop and the triangle become the first shared named positions? The preamble says to ask before adding a new kind of example.