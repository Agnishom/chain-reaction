# Architecture

_Kept current with the code: a commit that changes anything described here updates this document
in the same commit._

This document describes the web app as built, from the rules engine to the user interface, for an
engineer new to the project. It states what each layer is responsible for, where its invariants are
enforced and tested, and how a move travels through the layers. The aims and principles behind it
are in the [preamble](../preamble.md); the terms (chip, configuration, threshold, unstable, firing,
stabilization, odometer, owner, capture, move) are those of the [glossary](glossary.md). A few more
terms of the engine (wave, endless, settling, skipped, out) are defined
[below](#terms-of-the-engine). Decisions and their reasons are in the design notes
([links below](#further-reading)), not here. The algorithm that plays the game has its own
document, [algorithm.md](algorithm.md). The everyday commands (install, test, build, serve) are in
the [README](../README.md).

## Layers

```text
          theory/ (Lean 4 + Mathlib)        justifies, in doc comments
                       ┆
  crates/engine ───────┘   pure rules: graphs, players, boards, stabilization, games
        │
        ├── crates/ai      pure agents (Random, Greedy, Search) and the arena
        │
  crates/protocol          pure wire data: setups, boards, records, messages, host and guest machines
        │
  crates/net               iroh transport: frames, handshake, sessions, reconnection
        │
  crates/wasm-interface    the interface's data types, shared by the two modules; no bindings
        │
        ├── crates/wasm      module loaded at start: Game handle, computerMove, Study
        └── crates/wasm-net  module loaded to play online: NetHost, NetGuest, PeerKey, qrMatrix
        │
  web/                     Svelte UI: modes of play, match loop, board, animation
```

Each layer depends only on the layers above it. `crates/ai` depends on the engine alone.
`crates/wasm-interface` depends on the engine and the protocol; `crates/wasm` on them, the
algorithm and the interface; `crates/wasm-net` on the protocol, net and the interface (and, in its
tests only, on `crates/wasm`). The two are built into two WebAssembly modules, which share no Rust
values ([design](design/wasm-split.md)); the web UI reaches the crates only through their
bindings. The
workspace ([Cargo.toml](../Cargo.toml), `[workspace.lints]`) forbids `unsafe_code` in every member
(the seven library crates under `crates/` also say `#![forbid(unsafe_code)]`; the devlog tool in
`tools/devlog` relies on the workspace lint alone), and denies warnings, `missing_docs`, Clippy's pedantic group,
`wildcard_enum_match_arm`, `unwrap_used`, `expect_used`, `panic` and `indexing_slicing`.
[clippy.toml](../clippy.toml) allows unwrapping, `expect`, `panic` and indexing in tests, where
they are assertions.

Two numberings recur, and must not be confused:

- A **vertex** of the protocol and the interface (`Vertex(u32)`) is the position of a cell among the
  cells of the board, in row-major order, holes skipped.
- A **hole** (`Hole(u32)`) is `row · cols + col` over the full `rows × cols` rectangle.

A hole earlier in the rectangle shifts the vertex numbers of later cells, not their hole numbers. In
TypeScript both are `number`. In the engine the vertex type of a grid is `Cell`.

## Engine

[crates/engine](../crates/engine/src/lib.rs) (`chain-reaction-engine`) holds the rules. It is pure
and deterministic: no I/O, no randomness, no runtime dependencies. All sets and maps are `BTreeSet`
and `BTreeMap`, traversed in the order of the vertex type, which exists for determinism only.

| Module                                                     | Responsibility                                                                                               |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| [graph.rs](../crates/engine/src/graph.rs)                  | `trait Graph` and its implementations; `Cell`; `ConnectedGraph`                                              |
| [player.rs](../crates/engine/src/player.rs)                | `Players` (the number of players, at least 2) and `Player` (one of them, from 0 in turn order)               |
| [board.rs](../crates/engine/src/board.rs)                  | `Board`, `Stack`, `Content`, and the typestates `Stable` and `Placed`                                        |
| [stabilization.rs](../crates/engine/src/stabilization.rs) | stabilization in waves, the exact test for an endless stabilization, `Wave`, `Waves`, `Stabilization`, `Settling` |
| [game.rs](../crates/engine/src/game.rs)                    | `EndRule`, `Setup`, `Game` (setup and history, with derived `Status`), `End`, `Outcome`, `MoveReport`, `longest_game` |

### Terms of the engine

These are defined in the module docs of [stabilization.rs](../crates/engine/src/stabilization.rs)
and [game.rs](../crates/engine/src/game.rs), and used throughout the code and this document.

- A **wave** fires every vertex that is unstable at its start, each exactly once.
- A stabilization is **endless** when it never ends; the theory says it _diverges_. A move whose
  stabilization ends is called _stabilizing_ here.
- The **settling** of a stabilization is how it ends: `Settling::Stable(board)` or
  `Settling::Endless(board)`.
- A player is **skipped** when the turn passes over them because they cannot add a chip anywhere
  (every vertex holds another player's chips). They stay in the game.
- A player is **out** under Elimination only: they have moved and own no chips. A player who is out
  never moves again.

### Graphs

`trait Graph` has an associated `Vertex: Copy + Ord + Debug`, `vertices`, `neighbours`, and
defaults `degree` (the number of neighbours, which is the threshold) and `contains`. Its laws
(symmetry, irreflexivity, closure, no repeated neighbours, containment, degree) are written on the
trait. The implementations are:

- `Grid`: the square grid, 4 directions.
- `HexGrid`: offset coordinates, odd rows shifted right by half a cell. A cell touches its left and
  right neighbours in its row. In an adjacent row, a cell of an even row touches the columns `c − 1`
  and `c`, and a cell of an odd row the columns `c` and `c + 1`. An interior cell has 6 neighbours;
  a corner has 2 or 3.
- `Induced<G>`: the subgraph induced by a set of kept vertices (a grid with holes; Mathlib's
  `SimpleGraph.induce`). `Induced::new(graph, kept)` is checked and fails with `NotAVertex`, naming
  the least kept value that is not a vertex. `Induced::without(graph, removed)` is unchecked and
  ignores values that are not vertices. A degree, and so a threshold, counts only kept neighbours,
  so a cell next to a hole fires sooner.
- `AdjacencyGraph`: vertices `Node(0..n)` from a list of edges, used by tests. `AdjacencyGraph::new`
  fails with `EdgeError::{SelfLoop, OutOfRange}`.

`Grid` and `HexGrid` share `Cell`, so the types do not tell a square cell from a hexagonal one.
`Cell` has private fields, `row()` and `col()`; only `Grid::cell` and `HexGrid::cell` create one,
so it is in bounds for the grid that made it. Cells are ordered row-major.

`ConnectedGraph<G>` is a smart constructor: `ConnectedGraph::new` checks once, by depth-first
search, that the graph has at least 2 vertices (else `GraphError::TooFewVertices`) and is connected
(else `GraphError::Disconnected`). Everything the rules do takes a `&ConnectedGraph<G>`, so every
degree is at least 1 and the empty board is stable.

### Players

`Players::new(count: u8)` fails with `PlayersError::TooFew` below 2. The engine sets no upper
limit; the limit of 6 is the protocol's (`LIMITS`, checked by `Rules::new`). Turn order comes from
`first()`, `all()`, `next(player)` (the next one, cyclically; it gives the Misère winner) and
`after(mover)` (every player after the mover in turn order, the mover last), which gives the next
player and the skipped ones.

### Boards and typestates

`Board<V>` stores only nonempty vertices, as `BTreeMap<V, Stack>` with
`Stack { owner, chips: NonZeroUsize }`: an owned vertex with no chips, or chips with no owner, is
unrepresentable. A board does not know its graph. It is read through `content(v)` (a `Content`,
`Empty` or `Owned(Stack)`), `stacks()`, `total()` and `chips_of(player)`. Chip counts saturate at
`usize::MAX`, which no game reaches because of the turn bound.

`Stable<V>` is a board with no unstable vertex, and `Placed<V>` a stable board with one chip just
added, carrying the mover and the vertex. Only a `Placed` can be stabilized. The constructors and
operations are crate-private (`pub(crate)`): `Stable::empty`, `Board::stability(graph)`,
`Stable::add_chip` (which validates a move: a vertex of the graph, empty or the mover's) and
`Stable::legal_moves`. Outside the crate, the only way to make a move is `Game::play`, and the only
`Stable` values a caller can get are those a game hands out: in `Status::ToMove`, and in the
`Settling::Stable` of a move's report.

### Stabilization

`Waves<G>` is the iterator of the waves of a move: it holds the graph (or a reference to one,
since `&G` is a `Graph` too), the mover and the board reached, and each step fires one wave
(`fire_wave`, in closed form: what each vertex keeps plus one chip per firing neighbour) from that
board, until a board is stable. It takes the board to fire from rather than cloning it, so a wave
costs one copy of a board, as before `Waves` existed (it is on the path of every move the search
expands). Only the engine starts one, from a board of a move. `stabilize`
(crate-private) follows it from the placed board: if the board is stable, stop with
`Settling::Stable`; otherwise take the next wave and add its fired vertices to the set fired so far;
once every vertex of the graph has fired in this stabilization, stop with
`Settling::Endless(board)`, the board after that wave (not stable). Every vertex that receives a chip is given the mover as owner. This equals copying the
firing vertex's owner only because the move started from a stable board, which the `Placed`
typestate guarantees. A capture (`Wave::captured`) is an owner change from one player to another;
empty to owned is not one.

The result is a `Stabilization`, read through `waves()` (empty if the placed board was already
stable) and `settling()`. Each `Wave` has `fired()` (never empty), `captured()` and `after()` (the
board after it).

The loop has no fuel. Its exactness and termination rest on theorems (see [Theory](#theory)). The
last column says where the engine's doc comments cite each one; the others stand behind the cited
ones.

| Claim                                                                    | Lean                                                                            | Cited in         |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------- | ---------------- |
| a wave is a legal sequence of firings, and equals them in any order      | `legal_of_nodup`, `fireAll_eq_wave` (Waves.lean)                                | —                |
| iterated waves are a legal firing sequence                               | `legal_sequenceOfWaves` (Waves.lean)                                            | stabilization.rs |
| "every vertex has fired" holds exactly when the stabilization is endless | `Stabilizes.exists_not_mem`, `diverges_iff_exists_legal_forall_mem` (Divergence.lean) | stabilization.rs |
| waves until stable or all fired terminate on a connected graph           | `exists_runWavesUntilAllFired` (Waves.lean)                                     | stabilization.rs |
| receivers become the mover's after a move from a stable board            | `Board.owner_eq_of_unstable` (Owners.lean)                                      | stabilization.rs |
| the final board, owners included, does not depend on the order of firing | `Board.play_eq_of_isMove` (Owners.lean)                                         | stabilization.rs |
| the odometer does not depend on the order of firing                      | `Stabilizes.perm` (Abelian.lean)                                                | —                |
| after an endless move, every chip on the board is the mover's            | `Board.eventually_owner_eq` (Owners.lean)                                       | —                |
| a stable board holds at most 2m − n chips                                | `total_add_card_le_of_stable` (TurnBound.lean)                                  | —                |
| at most 2m − n moves of a game stabilize                                 | `Board.Plays.length_add_card_le` (Game.lean)                                    | game.rs          |
| after 2m − n moves, every next move is endless                           | `Board.Plays.diverges_addChip` (Game.lean)                                      | game.rs          |

Together the last two give `longest_game` = 2m − n + 1: at most 2m − n stabilizing moves, then one
endless move. `Board.eventually_owner_eq` is the theory behind the mover winning an endless move.

### Games

`EndRule` is `Elimination` (the default), `MostChips`, `OneOwner`, `FixedHorizon { moves }` or
`Misere`; the rules are defined in [end-rules.md](design/end-rules.md). `longest_game(graph)` is
the sum of the degrees − n + 1 (at least 1). `Setup::new(graph, players, end_rule)` fails with
`SetupError::MisereNeedsTwoPlayers` unless there are exactly 2 players under Misère,
`OneOwnerNeedsThreePlayers` with fewer than 3 under One owner, and
`HorizonOutOfRange { longest }` for a horizon outside `1..=longest_game`.

`Game<G: Graph + Clone>` has private fields and is built only by `Game::new`, `Game::play` and
`Game::replay`, so its status, the players who have moved and the players who are out are always
what its history leads to. It is read through `setup()`, `history()`, `status()`, `board()`,
`out()`, `legal_moves()` and `reaction()`. `reaction()` is `Some` exactly when the game ended by
`End::Endless`: a fresh `Waves<ConnectedGraph<G>>` from the final board, owning a clone of the
graph, which continues the last move's waves where its report stops and never ends (every vertex
has fired, so the move diverges). It holds one board, so following it takes constant memory. The protocol uses it as `Game<BoardGraph>`. `Status` is
`ToMove { player, position: Stable }` or `Over { end, board }`, where `board` is the final board,
which is not stable after an endless move.

`End` says why the game ended and who won. `Outcome` is `Won(player)` or `Drawn`, and
`End::outcome()` reads it from any end; the algorithm and its arena read results only through it.

| End                               | When                                                         | Result                           |
| --------------------------------- | ------------------------------------------------------------ | -------------------------------- |
| `Endless { winner, mover }`       | the last move is endless, under any rule                     | the mover; the other under Misère |
| `Eliminated { winner }`           | Elimination: one player is left                              | that player                      |
| `OneOwner { winner }`             | One owner: all have moved, and one player owns every chip    | that player                      |
| `Horizon { outcome }`             | Fixed horizon: the `h`-th move stabilized                    | most chips, drawn on a tie       |
| `NoOneCanPlace { outcome }`       | nobody who is not out can add a chip                         | most chips, drawn on a tie       |

Most chips and Misère have no end of their own: only an endless move or `NoOneCanPlace` ends them.
`Game::play(v)` is a functional update, whose steps apply in order:

1. `Status::ToMove { player, position }` gives the mover, else `MoveError::GameOver`.
2. `Stable::add_chip` gives a `Placed`, or `MoveError::NotAVertex` /
   `OccupiedByOther { owner }`.
3. `stabilize`.
4. `Endless`: the game is over with `End::Endless { winner, mover }`; the winner is the mover, or
   `players.next(mover)` under Misère. Nobody is put out. This step comes first, so an endless
   `h`-th move under Fixed horizon ends as `Endless`, won by its mover, not as `Horizon`.
5. `Stable`: under Elimination, players who have moved and own no chips are out, and one left ends
   the game; under One owner, the game ends once all have moved and one player owns every chip;
   under Fixed horizon, it ends after `h` moves. Otherwise the next player in turn order who is not
   out and has a legal move is to move; those passed over are reported as skipped. If nobody can
   place, the game ends with `End::NoOneCanPlace` (never observed; the theorem is
   [open](../devlog/items/thm-someone-can-place.md)).

Only Elimination puts players out, and a player who has not moved is never out: one skipped before
their first move stays in. Under the other rules a player with no chips may add one again at an
empty vertex. The mover always owns a chip after a stabilizing move (the one added, or one sent by
the last wave), so the mover is never out and the next turn is well defined. Only the mover's chips
move during a stabilization, so the other players' counts can only fall: whether a player is put
out during the stabilization or after it makes no difference.

`play` returns the new `Game` and a `MoveReport`, read through `mover()`, `vertex()`, `placed()`
(the board just after the chip was added), `stabilization()` (the waves, for animation),
`eliminated()` (empty except under Elimination) and `skipped()` (empty when the game is over).
`Game::replay(setup, moves)` folds `play` and fails with `ReplayError { index, error }` at the
first illegal move.

## Theory

[theory/](../theory/ChainReaction.lean) is a Lean 4 + Mathlib theory of the same rules on any finite
`SimpleGraph`, checked with warnings as errors. Modules: `Graph` (the square grid), `Firing`,
`TurnBound`, `Abelian`, `Divergence`, `Waves`, `Owners` (boards with owners, moves), `Game`
(sequences of moves), `Counterexamples`. The engine's doc comments cite some of the theorems of the
[table above](#stabilization), as its last column says.

The theory and the engine model the rules differently in places:

- Lean's waves ([Waves.lean](../theory/ChainReaction/Waves.lean)) work on chip configurations only;
  owners are added separately, by `Board.owner_fireAll_addChip`
  ([Owners.lean](../theory/ChainReaction/Owners.lean)), which gives the owners during a move in
  closed form.
- Lean's `runWavesUntilAllFired` takes fuel; the engine's loop has none, and
  `exists_runWavesUntilAllFired` is why it needs none.
- Lean says _diverges_ where the engine says _endless_.
- `Board.Plays` ([Game.lean](../theory/ChainReaction/Game.lean)) is a sequence of legal moves by any
  players in any order: it has no turn order and no end rule, and the theory formalizes no winner.
  The [game.rs](../crates/engine/src/game.rs) module doc explains why its bounds still hold under
  every end rule: each rule only skips players or ends the game earlier.

[Counterexamples.lean](../theory/ChainReaction/Counterexamples.lean) refutes two rules that seemed
natural for ending a game, and so bears on the end-rule design: "a loop in which every vertex has
one owner wins for that owner" fails on K₂ (the 1 × 2 grid), where the first move is endless but
one vertex is always empty; and "once every vertex has the same owner, the game is over" fails on
the 3 × 3 grid, where another player can place again and go on to win.

The theory has no hexagonal grid, no induced subgraph, no turn order and no end rule; its theorems
hold for any finite connected graph, so they cover every board. But nothing formally links the
engine's adjacency to a Lean graph: not `Grid` to Lean's `grid` (`pathGraph m □ pathGraph n` on
`Fin m × Fin n`, in [Graph.lean](../theory/ChainReaction/Graph.lean)), which agree by inspection
only, and not `HexGrid` or `Induced`, which have no Lean counterpart. There is no differential test
between the Lean definitions and the engine yet
([theory-vs-engine](../devlog/items/theory-vs-engine.md)).

## Protocol

[crates/protocol](../crates/protocol/src/lib.rs) (`chain-reaction-protocol`) is pure and sans-IO:
plain wire data, the one path by which it becomes trusted, and the host and guest state machines,
which take events and return messages to send. It depends on the engine, serde, postcard, rand and
rand_chacha.

| Module                                          | Responsibility                                                                                                   |
| ----------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| [grid.rs](../crates/protocol/src/grid.rs)       | `Setup`, `Board`, `EndRule` as wire data; `LIMITS`; `board_graph`; `BoardGraph`, `Tiling`; `Rules` (the checked setup); `SetupError` |
| [random.rs](../crates/protocol/src/random.rs)   | `random_board(rows, cols, seed)`, and its parts: `orbits`, `fair`, `search`, `hole_bounds` and constants         |
| [record.rs](../crates/protocol/src/record.rs)   | `Record` (setup and moves) and `Replica` (a game every move of which was played)                                 |
| [message.rs](../crates/protocol/src/message.rs) | `Hello`, `ToHost`, `ToGuest`, `VERSION`, `ALPN`, `MAX_FRAME`, the postcard codec                                 |
| [host.rs](../crates/protocol/src/host.rs)       | `Host<P>`: seats guests, orders all moves, broadcasts the record                                                 |
| [guest.rs](../crates/protocol/src/guest.rs)     | `Guest`: checks every state it receives, proposes moves                                                          |

**Setups.** `Setup { rows, cols, players, board, end_rule }` is unchecked data; `Board` is `Classic`,
`Holes(Vec<Hole>)` (holes in increasing order) or `Hexagon`. `Rules::new(setup)` is the only check,
shared by hot-seat and online play. It runs `board_graph(rows, cols, &board)` first, which is also
used by random.rs and the tests. In order it rejects: rows and columns outside `LIMITS` (2..=12
each), holes out of order (duplicates included), holes outside the rectangle, fewer than 2 cells, a
disconnected board, players outside 2..=6, and the end-rule errors of `game::Setup::new`. It builds
`BoardGraph::{Classic(Grid), Holes(Induced<Grid>), Hexagon(HexGrid)}`, which implements `Graph` by
delegating to its variant (a board with holes is built by `Induced::without`, once its holes are
checked), and tells its `Tiling` (`Square` or `Hexagonal`) by `tiling()`. `Rules` caches the cells in row-major order so that
`Rules::cell(Vertex)` and `Rules::vertex(Cell)` (binary search) are inverse; it also gives
`setup()`, `engine()` (the engine's setup), `cells()`, `player(index)`, `player_count()` and
`start()` (a new engine game). `Board::Holes(vec![])` is a full square grid but not equal to
`Board::Classic`.

**Records and replicas.** `Replica` has private fields and is built only by `Replica::new`,
`from_record`, `play` (persistent) and `extend`, each of which plays every move through the engine:
a replica's history is legal by construction. `extend(record)` rejects, in order, another setup
(`OtherSetup`), a shorter history (`Shorter`), a changed move (`Rewritten { index }`), and an illegal
new move (`Illegal { index, error }`).

**Messages.** Each side first sends `Hello { version }`, whose encoding never changes. Any other
change to the wire bumps `VERSION` (now 2: the setup carries the board and the end rule)
[`protocol-version` tag in message.rs](../crates/protocol/src/message.rs). Then frames carry
`ToHost::{Join, Move { ply, vertex }}` and `ToGuest::{State { seats, record }, Full, Rejected { ply,
vertex, reason }}`. `decode` never panics, rejects trailing bytes (`Malformed`) and inputs over
`MAX_FRAME` = 64 KiB (`TooLarge`); the largest possible state fits.

**Host.** `Host<P>` (generic over the peer identity) holds a `Replica` and one `HostSeat` per player
(`Here`, `Open`, `Guest { peer, connected }`). `Host::new(rules, &[SeatChoice])`, one
`SeatChoice::{Here, Open}` per player, creates the lobby, or fails with `HostError::SeatCount`; a
host with no open seat has already started. Its events are `receive(peer, ToHost)` and
`leave(peer)`, which return a new `Host` and a list of `Effect`s (`Send`, `Close`), and
`play(vertex)` (a move from a `Here` seat), which returns `Result<(Host, Vec<Effect>), Rejection>`.
The invariants, stated in the module doc: one seat per player, in turn order; a peer holds at most
one seat; the game has started exactly when no seat is open; there are no moves before the start,
and no seat opens again after it; a guest's seat is marked disconnected only after the start
(before it, a leaving guest gives up the seat, which opens again); once started, every seat keeps
its holder. The doc of `Host::receive` adds that a join never changes another peer's seat.

A move is rejected in the order `NotStarted`, `NotYourTurn`, `Stale` (wrong ply, for a guest's
move only: `Host::play` is never `Stale`), `Illegal`. Once the game is over nobody is to move, so
the turn check passes and a move is rejected as `Illegal(GameOver)`, or as `Stale`. After a change
of the seats or the record, the host sends every connected guest a `State` with the whole record
and the seats as that guest sees them (`Host`, `You`, `Guest { connected }`, `Open`). A `Join` that
changes nothing (a reconnection before the host noticed the loss) sends a `State` to the joiner
alone, so that one peer cannot flood the others. A `Join` with no seat to take gives `Send(Full)`
and `Close`.

**Guest.** `Guest` is `Waiting` or `Joined(Box<Table>)`. A first `State` must pass
`Replica::from_record`, a later one `Replica::extend`; then the seats are checked, in the order of
`SeatsError`: one seat per player (`Count`), exactly one `You` (`NoneYours`, `SeveralYours`), no
open seat once a move exists (`OpenWithMoves`), and, once the game has started, no seat open again
(`Reopened`) and the guest's own seat where it was (`Moved { was, now }`). The guest cannot check
that other seats keep their holders, since `SeatView::Guest { connected }` carries no identity. A
failing state is returned as a `Problem` (`Record`, `Divergence` or `Seats`) and changes nothing.
`receive` returns an `Update`: `State { new_moves }`, `Full` or `Rejected { ply, vertex, reason }`.
`propose(vertex)` checks the move by a trial play and returns `ToHost::Move { ply, vertex }`, or a
`ProposeError` in the order `Waiting`, `NotStarted`, `NotYourTurn`, `Illegal`; the guest adopts the
move only when a later `State` contains it.

## Net

[crates/net](../crates/net/src/lib.rs) (`chain-reaction-net`) drives the state machines over iroh.
Tasks run on `n0_future::task::spawn` (tokio natively, `wasm-bindgen-futures` in the browser) and
talk to the session handles over tokio channels. Every handle method takes `&self`, and concurrent
calls of `next` are served one after another.

- [frame.rs](../crates/net/src/frame.rs): a frame is a 4-byte big-endian length and a postcard body.
  `handshake` writes our `Hello`, reads theirs, and fails on a version mismatch. `Violation` is
  `VersionMismatch`, `TooLarge`, `Truncated`, `Malformed`, `Silent` or `Backlog`; only `Malformed`
  is recoverable, and `Tolerance` allows 8 of them (`MALFORMED_LIMIT`). Connections are closed with
  QUIC application codes, `CloseCode::{Left, HostLeft, Full, VersionMismatch, Replaced, Violation}`
  (1 to 6 on the wire; `CloseCode::of` reads them back); a version-mismatch close carries the
  closer's `Hello`.
- [host.rs](../crates/net/src/host.rs): `HostSession::start(endpoint, host)` serves the ALPN
  `chain-reaction/game` on an iroh `Router`. The session is `Host<EndpointId>`: a seat belongs to
  an iroh endpoint id. One driver task owns the `Host` and handles one input or command at a time;
  each connection has its own task, which does the handshake within 10 s (`HANDSHAKE_TIMEOUT`, else
  `Silent`), then races reading against writing from a bounded outbox of 32 frames
  (`BACKLOG_LIMIT`). A full outbox closes the connection with `CloseCode::Violation`, reports
  `Violation::Backlog` and runs `Host::leave` for that peer. A guest leaves by closing the
  connection, so a guest that ends its stream cleanly is closed with `Violation` too. Each
  connection gets a `ConnectionId` when it is accepted, and the newest connection of a peer, by
  that id, replaces the older one (`Replaced`); so an older connection with a slow handshake is the
  one closed. Messages and ends from a connection that is not the peer's current one are ignored.
  The handle's methods: `ticket()` (an `EndpointTicket` of the endpoint's current address, which
  guests join with; in the browser, wait until the endpoint is online, so that the ticket names
  its relay), `play(vertex)` (`PlayError::Rejected(Rejection)` or `Ended`), `next()` and `close()`.
  `next` yields `HostUpdate::{Changed { seats, record }, Problem { peer, problem }}`; a first
  `Changed` reports the seats and the record at the start. The session owns its endpoint: `close`
  closes every connection with `HostLeft`, then shuts down the router and the endpoint.
- [guest.rs](../crates/net/src/guest.rs): `GuestSession::join(endpoint, host: EndpointAddr)`
  spawns a task that connects: the QUIC connect, `open_bi`, the handshake and the write of
  `ToHost::Join`, all within 10 s (`CONNECT_TIMEOUT`, else `Loss::TimedOut`; the guest does not use
  `HANDSHAKE_TIMEOUT`). Once connected, it feeds frames to the `Guest` for as long as the
  connection lives, with no timeout. It keeps the same `Guest` across connections, so a
  reconnection must extend the game it had. To take a seat back after a reload, a guest needs an
  endpoint with the same secret key. The first status is `Connecting`, then `Connected` or
  `Reconnecting { attempt, cause }`; the attempt counter starts again after each connection.
  Losses (`Unreachable`, `TimedOut`, `Dropped`, `Breach`, `Expelled`) are retried after 1, 2, 4, 8,
  8, … seconds; ends (`Full`, `VersionMismatch { ours, theirs }`, `Left`, `HostLeft`, `Replaced`,
  `Refused`, `EndpointClosed`) stop the session.
  - How a loss or an end is read: a host's close with `Full`, `HostLeft`, `Replaced` or
    `VersionMismatch` ends the session (`theirs` is an `Option`, read from the closer's `Hello`);
    `Violation` from the host is `Loss::Expelled`; `Left` or an unknown code is `Loss::Dropped`.
    `End::Refused` is a QUIC crypto (TLS alert) error, `0x100` to `0x1ff`, during the connect: a
    wrong ALPN, or not the endpoint of the ticket. More than `MALFORMED_LIMIT` malformed frames
    close the connection with `Violation` and reconnect (`Loss::Breach`). On `ToGuest::Full` the
    guest closes with `Full` and ends.
  - `play(vertex)` returns `PlayError::NotConnected` while there is no connection, and otherwise
    `Propose(ProposeError)` if the guest refuses the move. `next` yields
    `GuestUpdate::{Connection(status), State { seats, record, new_moves }, Rejected { ply, vertex,
    reason }, Problem(GuestProblem::{State, Violation})}`. A state that changes nothing is reported
    only if it is the first on its connection, which is what a reconnection waits for.
  - The endpoint stays the caller's: `close` only closes the connection with `Left`, and the
    session then reports `End::Left`.

## WebAssembly bindings

The browser has two WebAssembly modules, each built by wasm-bindgen from a crate of its own, with
its own generated bindings ([design](design/wasm-split.md)):
[crates/wasm](../crates/wasm/src/lib.rs) (`chain-reaction-wasm`: the game, the computer and the
analysis), which the page loads at start, and [crates/wasm-net](../crates/wasm-net/src/lib.rs)
(`chain-reaction-wasm-net`: online play and the QR code of the join link), about nine times larger
for iroh and its TLS and relay code, which the page loads only to play online (see
[Web UI](#web-ui)). They share no Rust values: the data they take and return is that of
[crates/wasm-interface](../crates/wasm-interface/src/lib.rs) (`chain-reaction-wasm-interface`),
which each compiles in, so a value passes from one to the other only as the page's plain data,
which the receiving module parses as it parses any input (a lobby's setup by `Rules::new`, with
the network module's own copy of the engine).

Neither holds game logic; they convert between JavaScript values and Rust types. The hot-seat
operations exist twice: a plain Rust function, used by the tests (`Game::new`, `restart`, `setup`,
`view`, `play`, `preview`, `random_board`, `horizon_limits`), and a `#[wasm_bindgen]` wrapper (`play_js`, exported as
`play`) that takes and returns `tsify::Ts<T>`. `defaultSetup` and `setupLimits` only wrap the
constants `DEFAULT_SETUP` and `SETUP_LIMITS`. Online play keeps only its parsing testable natively
(`lobby_host`, `parse_ticket`, `PeerKey::text`, `PeerKey::parse`); its asynchronous methods exist
only as bindings, which return a `js_sys::Promise`.

The bindings' tests run natively, not in WebAssembly: `cargo test --workspace` compiles the crates
for the host, which works because their Cargo.toml ([wasm](../crates/wasm/Cargo.toml),
[wasm-net](../crates/wasm-net/Cargo.toml)) declare `crate-type = ["cdylib", "rlib"]`. This is why
the plain twins exist: the wrappers cannot be called natively. Nothing runs the WebAssembly build
under a Rust test harness; the only tests of the real modules are
[layout.test.ts](../web/src/lib/layout.test.ts),
[previewer.test.ts](../web/src/lib/previewer.test.ts),
[undo.test.ts](../web/src/lib/undo.test.ts) and
[replay.test.ts](../web/src/lib/replay.test.ts) (the engine's) and
[qr.test.ts](../web/src/lib/qr.test.ts) (the network's), under Vitest.

- [wasm-interface](../crates/wasm-interface/src/lib.rs) defines the data types the two modules
  share (setups, boards, views, moves and their errors, `SETUP_LIMITS`), and each module adds its
  own on them: [interface/computer.rs](../crates/wasm/src/interface/computer.rs) and
  [interface/analysis.rs](../crates/wasm/src/interface/analysis.rs) in the engine's (whose
  `interface` module re-exports the shared types), and
  [interface.rs](../crates/wasm-net/src/interface.rs), online play's, in the network's
  [`wasm-interface-types` tag](../crates/wasm-interface/src/lib.rs). tsify generates their
  TypeScript declarations into the `.d.ts` that wasm-bindgen writes for each module, so the shared
  types are declared in both (structurally the same type to TypeScript). With its `arbitrary`
  feature, which only the modules' dev-dependencies turn on, the crate also gives the tests' setups
  (`arbitrary::any_setups`). Rules: sum types are unions
  tagged by `kind` in camelCase; no `Option` fields and no maps; numbers are `u32` (a `u64` would be
  a `BigInt`). Conversions from upstream types are exhaustive `match`es, so a new variant upstream
  fails to compile until the interface maps it. A pitfall: `#[serde(tag = "kind", rename_all =
  "camelCase")]` on an enum renames the variants (the `kind` values) but not the fields of struct
  variants, so a multi-word field there needs its own `#[serde(rename = ...)]`, as `new_moves` →
  `newMoves` has. The fields of a struct (such as `Setup.end_rule` → `endRule`) are renamed by the
  struct's `rename_all`.
- `Game` (lib.rs) is the hot-seat handle. JavaScript builds one with `new Game()` (the constructor
  `new_js`, with `DEFAULT_SETUP`; it throws a `JsError` if that setup were rejected) and then calls
  `restart(setup)`. The exported methods are `restart`, `setup`, `view`, `play`, `preview` and
  `reaction`. Behind them, the private `Game::start` parses an interface `Setup` with `Rules::new`,
  lists the cells with their thresholds (index = vertex) and holds an engine `Game<BoardGraph>`.
  `restart(setup)` replaces the game only on success. `play(vertex)` and `preview(vertex)` share
  the private `attempt`, which checks, in order, game over, the vertex, then the engine (whose
  `play` takes the game by reference and returns the next one), and converts the `MoveReport`
  wave by wave (snapshots of contents and chip counts, fired and captured vertices, the settling,
  eliminated and skipped players, and the `GameView` after the move, by `view_of`). `play` then
  swaps in the new engine value; `preview` drops it, so it returns what `play` would and changes
  nothing (the property test `a_preview_is_the_move_it_previews`). `Cells` (the cells with their
  vertices, and the players) does the conversions of boards and waves, and is shared by cloning
  with each `Reaction`. `reaction()` returns `Reaction | undefined`: after a game that ended by an
  endless move, a cursor holding the engine's `Waves` and a copy of the `Cells`, independent of
  the `Game` (which may restart meanwhile); its `next()` computes and converts one more `Wave`
  (`undefined` if the waves ended, which they never do), and `free()` releases it. Free functions: `defaultSetup`
  (9 × 6, 2 players, Classic, Elimination), `setupLimits`, `randomBoard` and `horizonLimits`
  (1..=`longest_game`, suggested min(cells, longest)).
- [computer.rs](../crates/wasm/src/computer.rs), with its types in
  [interface/computer.rs](../crates/wasm/src/interface/computer.rs): `computerMove(request)` takes a
  `ComputerRequest { setup, history, seed, budgetMs }` and returns a `ComputerResult`: `chosen {
  vertex, depth, nodes }`, the move of the algorithm's `Search` (see [Algorithm](#algorithm)), or
  `rejected { error }`, where `ComputerError` is `setup`, `illegal { index, error }` (the first move
  of the history that is not allowed) or `gameOver`. The request is replayed by
  `Replica::from_record`, as a record from the network is, so its errors come in the protocol's
  order: a vertex off the board is reported as `notAVertex` even once the game is over, where
  `Game::play` would say `gameOver`. The search runs with `seeded(seed)` and
  `Budget::Time { limit: budgetMs, clock: BrowserClock }`, to any depth. `BrowserClock` reads
  `performance.now()` (an import declared with `wasm_bindgen`, so it works in a page and in a
  worker), keeps its latest reading so that it never decreases, and takes a reading that is not a
  time as the end of time, which ends the search. The plain twin `computer_move(request, clock)`
  takes any `Clock`; the tests use one that ticks a millisecond per reading. The search returns a
  cell, mapped back to a vertex by `Rules::vertex`; that the cell is on the board is not in the
  types, so the impossible failure, `OffBoard`, is thrown rather than hidden.
- [analysis.rs](../crates/wasm/src/analysis.rs), with its types in
  [interface/analysis.rs](../crates/wasm/src/interface/analysis.rs): a `Study` handle (a
  `wasm_bindgen` class) holds the study of one position for a viewer, the algorithm's
  `search::study` (see [algorithm.md](algorithm.md#studying-a-position)). `new Study({ setup,
  history, viewer })` replays the request by `Replica::from_record`, as the computer's is, and
  searches nothing; a request that is not a game in which someone is to move, or whose viewer is
  not a player, is answered `rejected { error }` at every call (`AnalysisError`: `setup`,
  `illegal { index, error }`, `gameOver` or `notAPlayer`). `study.nextDepth(budgetMs)` ranks every
  move one step deeper than the last answer (1 step at the first call) within the time, on
  `BrowserClock`, and returns a `DepthResult`: `deepened { steps, plies, ranking, positions, exact,
  nodes }`, `outOfTime` (nothing changed), `finished` (the last step was exact) or `rejected`.
  `study.expand({ path }, budgetMs)` ranks the moves of the node at `path` to the study's steps
  (1 before any), deepening from the fewest steps at which the node is within the horizon (or
  once, at 1 step, if it is beyond at every depth, since its expansion is then the same at each:
  `Study::reach` says which without searching), every attempt under one deadline `budgetMs` from
  the call, and keeping the deepest that completed; it returns an `ExpandResult`: `expanded { path, steps, reach, ranking, positions, nodes }`
  (`reach` is `within`, the scores of the study's tree, or `beyond`, a node on or below the
  horizon studied afresh one step deep), `outOfTime`, `refused { refusal }` (`illegal { index }`,
  a vertex off the board included, or `decided`) or `rejected`. A `Ranking` is `{ mover, ties }`,
  each `Tie` a run of moves of equal `score`, best first for `mover`; each `StudiedMove` has its
  `vertex`, `score` (`won { moves }`, `lost { moves }`, in plies from the position studied, or
  `estimate { value }`, in half chips, for the viewer), `line` (the moves expected after it) and
  `spread` (`measured { worst, best }` for the first `SPREADS` = 5 moves and the first move of
  each of the first 5 runs, which its run's card shows; otherwise `unmeasured`). Each `TreePosition` reported is `{ path, board, next, effect }`: the `Snapshot`
  after the path (converted by the same `Cells` as `Game`'s), `next` (`toMove { player }` or
  `over { end }`), and what the last move did, `Effect { explosions, captured, settling }`
  (firings over every wave, chips gained beyond the one added, stable or endless). The handle
  remembers the paths it reported, so each answer carries only the positions it names (its moves
  and the positions along their lines) that no earlier answer of the study did. The seed is fixed
  (`ANALYSIS_SEED`, 0), so the scores at a given number of steps are the same on every machine.
  The plain twins `Study::new`, `next_depth(limit, clock)` and `expand(path, limit, clock)` take
  any `Clock`; a cell the study names that is not on the board (`Misstudied`, which cannot happen)
  is thrown.
- [qr.rs](../crates/wasm-net/src/qr.rs), in the network's module: `qrMatrix(text)` returns a
  `QrMatrix { width, modules }` (the code of the `qrcode` crate, error correction level M,
  `width * width` modules row by row, `true` for dark, no quiet zone), and throws if the text fits
  in no code. The plain twin `qr_matrix` returns an `Option`.
- [wasm-net](../crates/wasm-net/src/lib.rs), the network's module: browser endpoints use iroh's
  `presets::N0` (public relays and address lookup).
  - `PeerKey`, an iroh secret key with no `Debug` and no `toString`: `PeerKey.generate()` (browser
    randomness, through getrandom's `wasm_js` backend), `PeerKey.fromText(text)` (`undefined` on
    bad text) and `key.toText()` (64 lowercase hex digits).
  - `NetHost.open(lobby, key)` runs `Rules::new` and `Host::new`, binds an endpoint, waits at most
    20 s (`ONLINE_TIMEOUT`) for it to come online, and resolves with `NetHost | OpenError`
    (`Setup`, `SeatCount`, `Unavailable { detail }` when the bind fails, or `Offline`). The ticket
    is read once the endpoint is online, and `ticket()` returns it synchronously.
  - `NetGuest.join(ticket, key)` takes the ticket as a plain string and resolves as soon as its
    endpoint binds, with `NetGuest | JoinError` (`BadTicket`, `Unavailable`). It does not wait for
    a connection: connecting and reconnecting arrive through `next()`.
  - `play`, `next` and `close` return promises. `next()` resolves with `HostUpdate.ended` /
    `GuestUpdate.closed` once the session is over. `NetGuest.close` closes the session and then
    the endpoint, which the guest session leaves to its caller. The methods take `&self` and share
    the session through an `Rc`, so a pending `next()` does not block `play`.

Semantic failures (a rejected setup, an illegal move or history, a failure to open or join) come
back as union values, never as exceptions. A call throws, or its promise rejects, when a JavaScript value does not
have the declared shape, when a result fails to serialise, and in one other case: `NetHost.close`
rejects if `HostSession::close` fails (a task of the router's shutdown failed), and
`computerMove` throws on `OffBoard` and `Study`'s methods on `Misstudied`, which cannot happen. The promise return
types of the online methods are written by hand (`unchecked_return_type`) and are not checked
against the Rust code.

## Algorithm

[crates/ai](../crates/ai/src/lib.rs) (`chain-reaction-ai`) plays the game: the `Agent` trait and
its law, the agents `Random`, `Greedy` and `Search` (alpha-beta with iterative deepening under a
node or time budget, over an explicit evaluation), and the arena that measures them on fixed seeds
under any end rule. It is pure and deterministic given a seed (`ChaCha8Rng`, passed in), sees the
game only through the engine's public interface, and reads every end from `End::outcome()`.
[algorithm.md](algorithm.md) describes it; [algorithm-results.md](algorithm-results.md) holds the
measured strength. The app uses `Search`, under a time budget, through the binding
`computerMove` (see [WebAssembly bindings](#webassembly-bindings)), in a Web Worker (see
[Against the computer](#modes-and-the-start-screen)), and, in the analysis mode, the study of a position
(`search::study`), under a time budget, through the binding `Study`, in a second worker; the
review of a finished game uses the same study in two workers of its own, one for its panel and one
that rates every move.

## Web UI

[web/](../web/src/main.ts) is TypeScript and Svelte 5, built with Vite. It holds no game rules:
whose turn, the legal vertices and the end come from the engine's `GameView`, and every picture of
a game in progress comes from engine snapshots. (The start screen's preview is computed in
TypeScript from the setup alone, by `layout.ts`; `layout.test.ts` checks it against the engine.)
Only [engine.ts](../web/src/lib/engine.ts) imports the generated JavaScript bindings of the
engine's module, and only [net.ts](../web/src/lib/net.ts) those of the network's; the rest import
the types they re-export, and the computer's worker and the analysis worker load their own
instances of the engine's module through `loadComputer` and `loadAnalysis`. The page imports the
engine's module at start, and net.ts only dynamically: [network.ts](../web/src/lib/network.ts)
`import()`s it the first time a game is hosted or joined (`loadNetOnce`, memoised by `loadOnce`; a
failed load is forgotten, so that the next attempt tries again), and starts that load sooner
(`preloadNet`): main.ts at once, alongside the engine's, when the page opens on a join link, and the
start screen when the pointer enters *Host online* or focus reaches it. Every other import of net.ts is `import type`,
which leaves no import in the built code, so Vite emits net.ts, its bindings and the network's
`.wasm` as a chunk of their own: a page that never plays online fetches `index.html`, the page's
script and stylesheet and the engine's `.wasm` (and a worker's script for a game against the
computer, the analysis or a review), never the network's. While the module loads, the page is in the
`opening` or `joining` mode, and shows "Opening the game…" or "Joining…" (a guest's "Connecting to
the host…" comes after, once `NetGuest.join` has resolved), with a progress bar
([DownloadBar](../web/src/lib/DownloadBar.svelte)) under it. network.ts fetches the network's
`.wasm` itself, from `NET_MODULE.url`, and hands `loadNet` the response, whose body a download
tracker ([download.svelte.ts](../web/src/lib/download.svelte.ts), `netDownload`) counts as the
bindings' init reads it (so the module still compiles as it streams in). The bar shows the bytes
counted against `NET_MODULE.bytes`, the module's size as built, which scripts/build-wasm records
beside it (`chain_reaction_wasm_net_bg.wasm.json`): a compressed response's `Content-Length` gives
the compressed size, while its body yields the bytes as sent before compression. More bytes than
recorded show an indeterminate bar, never a wrong share. The tracker marks a download stalled after
5 s without a byte, and the bar then says "Slow connection". The bar appears only after the
download has run for 300 ms (a CSS animation of its visibility), so a module the browser's HTTP
cache has shows none, and a module the service worker answers from its store (below) is not
followed at all: `followUnlessCached` returns a response marked with the header
`x-chain-reaction-cache: hit` untouched [`cache-hit-header` tag](../web/src/sw/offline.ts). A module that could not be loaded is the
failure `notLoaded` of the open or the join, which asks the player to check the connection or
reload the page: the chunk's files are named by their hash, so a page loaded before the site was
deployed again may not find them once they changed (the service worker keeps the bindings' chunk
of the page's build, but stores the `.wasm` only once fetched), and trying again helps only when
the page was offline. A reload then helps only without a service worker: with one, the page must
move to the new build first. The
exceptions are the tests: `layout.test.ts`, `previewer.test.ts`, `undo.test.ts`, `replay.test.ts` and `saved-game.test.ts` import the engine's generated
module itself (`./wasm/chain_reaction_wasm_bg.wasm?inline`, allowed by `assetsInclude` in
[vite.config.ts](../web/vite.config.ts)) and pass it to `loadEngine` as a `data:` URL, and
`qr.test.ts` passes the network's (`chain_reaction_wasm_net_bg.wasm?inline`) to `loadNet`. The
tracker's tests count bodies built in the test.

| Module                                                                              | Responsibility                                                                                                   |
| ----------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| [main.ts](../web/src/main.ts)                                                       | bootstrap: load the engine with the kept setup (and on a join link, the network's module alongside), create the play and the match, open the saved game straight back if the tab was in it, unfinished, when the page went away, mount `App`; the saved game's effects (`lastGame`, `keepGame`, this page's own copy, the tab's record of the game it shows in `sessionStorage`, the confirmation of the game shown as the page goes away) and the tabs' channel of presence |
| [engine.ts](../web/src/lib/engine.ts)                                               | `loadEngine` (whose game is a `GameHandle` with `preview`), `GameHandle` (the part of `Game` the match uses) and `ReactionHandle` (of `Reaction`), the engine's implementation of `BoardOracle`; `rehearse` and `replay` (the views after each prefix of a game's moves, for the review), each on a game of its own; `loadComputer` and `loadAnalysis`, for the workers |
| [play.svelte.ts](../web/src/lib/play.svelte.ts)                                     | the modes of play and the switching between them, the review of a finished game included (`review`, `leaveReview`), and the saved game opened again (`reopen`); a local game's id (`GameId`, in `LocalMode`); `screenOf`, `reloadSafe`, `hostChoices`, `computerSeats`                     |
| [saved-game.ts](../web/src/lib/saved-game.ts) | the saved local game, pure: `SavedGame`, the local game a mode shows (`localOf`, `gameOf`) and its save (`savedOf`), whether a player here moved in it (`movedHere`), its text (`savedText`, `SAVED_VERSION`) and its strict parse (`restoreGame`, to `Restored`), what becomes of the save (`keeping`, to a `Keeping` of `Save`s; `markedShown`), the newer of two (`latest`), the tab's record of the game it shows (`Shown`, `shownText`, `parseShown`), the game a page opens straight back into (`reopened`), the start screen's offer (`offerOf`), the notices' words (`saveNoticeText`); `drawGameId`, `isGameId` |
| [presence.svelte.ts](../web/src/lib/presence.svelte.ts) | whether another tab plays the game opened here: the pure `step` of a tab (its `TabId`) over `PresenceEvent`s, `parsePresenceMessage`, `createPresence` (`elsewhere`, `send`), with the channel injected |
| [update.svelte.ts](../web/src/lib/update.svelte.ts) | the page's update to a newer build: `Update`, the pure `step` over `UpdateEvent`s, `offersUpdate`, `createUpdater` (`current`, `send`), with its effects injected |
| [you-play.ts](../web/src/lib/you-play.ts)                                           | the seat you take against the computer or when hosting: `YouPlay`, `seatOf`, `offered`, `parseYouPlay`                           |
| [match.svelte.ts](../web/src/lib/match.svelte.ts)                                   | the match loop: ask the seat to move, play, animate, repeat; the reaction after an endless move                  |
| [moves.svelte.ts](../web/src/lib/moves.svelte.ts)                                   | `MoveSource = (request, signal) => Promise<Vertex>`; `localSeat` (picks on the board)                            |
| [preview.ts](../web/src/lib/preview.ts), [previewer.svelte.ts](../web/src/lib/previewer.svelte.ts) | the reaction preview: which picks are previewed and which move is made (`spreads`, `act`, pure), its keys (`previewKey`) and its cells' contents as announced (`spokenOf`); `createPreviewer`, which plays the preview's frames and skips them |
| [computer.svelte.ts](../web/src/lib/computer.svelte.ts)                             | the computer as a move source: `createComputer` (`source`, `stop`, `cancel`, `fault`), `moveSeed`, `workerConnect`, `faultText` |
| [computer.worker.ts](../web/src/lib/computer.worker.ts), [computer-protocol.ts](../web/src/lib/computer-protocol.ts) | the Web Worker that runs `computerMove`; the messages between it and the page   |
| [analysis-tree.ts](../web/src/lib/analysis-tree.ts) | the analysis panel's game tree, pure: what is known and opened, the study's rankings and lines merged in with structural sharing (`fromRanking`, `answered`, `lined`), what to ask next (`wanted`), the commands (`apply`), re-rooting after a move on the board (`reroot`), the tree of an earlier position shown again after an undo (`revisit`), what a node shows (`shown`), the moves suggested on the board (`suggested`) and the cells a card points at (`Hint`) |
| [analyst.svelte.ts](../web/src/lib/analyst.svelte.ts) | `createAnalyst` (`tree`, `progress`, `failure`, `history`, `show`, `played`, `act`, `freeze`, `stop`): starts the study of the position you are to move in, merges each step and expansion into the tree, asks for the nodes expanded, one at a time, and re-roots the tree after each move on the board, keeping the trees of the positions left for an undo; `ANALYSIS_MS` |
| [review.ts](../web/src/lib/review.ts) | the review of a finished game, pure: a move played rated against the best of a ranking of its position (`judged`, `compared`, `preference`, `isBest`), which position is rated next (`nextToRate`), stepping and its keys (`stepped`, `reviewKey`), the chart of the advantage (`chartOf`, `columnAt`), and the summary at the end (`summaryOf`, `severity`) |
| [rater.svelte.ts](../web/src/lib/rater.svelte.ts) | `createRater` (`marks`, `done`, `failure`, `start`, `select`, `stop`): rates every move of a finished game in the background, one study per position for its mover, in a worker of its own; `RATING_MS` |
| [undo.ts](../web/src/lib/undo.ts) | the analysis mode's undo, pure: how many moves are left when your last move and the replies after it are taken back (`undoneLength`), and the keys that ask for it (`isUndoKey`) |
| [analysis.worker.ts](../web/src/lib/analysis.worker.ts), [analysis-protocol.ts](../web/src/lib/analysis-protocol.ts) | the Web Worker that holds a `Study`; the messages between it and the page |
| [analysis-server.ts](../web/src/lib/analysis-server.ts) | what the analysis worker does, apart from the worker: `createAnalysisServer` (one study at a time, expansions first, then one step per task until its time is spent); `EXPAND_MS` |
| [analysis-text.ts](../web/src/lib/analysis-text.ts) | the words of the analysis: a score, in chips ahead or behind (`scoreText`, `scoreWords`), a move next to the best (`relativeText`, `chipsText`), what a move does (`effectText`), a run of equal moves (`tieText`), a cell's name and the board's coordinates (`cellName`, `columnName`, `rowName`), an error, a refusal, the study's progress (`progressText`); in a review, a move's rating (`ratingText`, `ratingWords`) and where the review stands (`reviewStepText`) |
| [tree-outline.ts](../web/src/lib/tree-outline.ts) | the tree's items in order, as a WAI-ARIA tree (`outline`: moves, runs of equal moves, "show all"), the trail back to now (`trail`), the keys (`keyAction`) and where the keyboard focus goes when the items change (`refocus`) |
| [tree-layout.ts](../web/src/lib/tree-layout.ts) | where the drawn tree goes, left to right (`layout`, `cardsFor`), its branches (`curve`, `branchWidth`) and the view: panning and zooming (`zoomed`, `kept`, `revealing`, `centredOn`) and which cards are near it (`inView`) |
| [mini-board.ts](../web/src/lib/mini-board.ts), [chips.ts](../web/src/lib/chips.ts) | a board in miniature as a few SVG paths (`miniBoard`, remembered per board by `rememberedBoard`); where a cell's chips sit (`slotsOf`, `chipRadius`), shared with `CellFace` |
| [outcome-bar.ts](../web/src/lib/outcome-bar.ts) | the tug-of-war bar of a move: how far a score leans your way (`lean`, `scaleFor`) and the range of the replies (`barOf`) |
| [online.svelte.ts](../web/src/lib/online.svelte.ts)                                 | adapts a host or guest session to move sources, seats, connection and notices                                    |
| [net.ts](../web/src/lib/net.ts)                                                     | the network's module: `loadNet` (the bindings `NetHost`, `NetGuest`, `PeerKey` and `qrMatrix`, once loaded from a response or a URL), `NET_MODULE` (its URL and size as built) and the types of online play; its values imported only by network.ts, dynamically (and by the tests) |
| [network.ts](../web/src/lib/network.ts)                                             | `Session`s over `NetHost` and `NetGuest`; peer keys; `netNetwork`, online play over a loader of the network's module, which reports a failed load as `notLoaded`; that module loaded at the first host or join (`loadNetOnce`; `preloadNet` to start sooner), its download followed (`netDownload`); the join link's QR code (`Hosted.qr`) |
| [setup.ts](../web/src/lib/setup.ts)                                                 | start-screen setups: `choose`, `adjust`, `ruleOfKind`, `unavailability`, `parseSetup`, `setupText`; `BoardOracle` |
| [kept-setup.ts](../web/src/lib/kept-setup.ts), [kept-key.ts](../web/src/lib/kept-key.ts) | the setup, the seat, the preview option and the saved game's text kept in `localStorage`, and the tab's record of the game it shows in `sessionStorage`; a key kept in storage, with a `KeyCodec`  |
| [link.ts](../web/src/lib/link.ts)                                                   | join links: `joinFragment`, `joinLink`, `joinTicket`                                                             |
| [share.ts](../web/src/lib/share.ts) | sharing through the share sheet: `shareable` (whether the browser has `navigator.share`), `ShareOutcome`, `shareOutcome` (a share's promise as `shared`, `cancelled`, `busy` or `failed`) |
| [layout.ts](../web/src/lib/layout.ts), [navigation.ts](../web/src/lib/navigation.ts) | cell geometry (square and hexagonal), `floatOver` (controls over a board); keyboard navigation (WAI-ARIA grid)  |
| [timeline.ts](../web/src/lib/timeline.ts), [frame.ts](../web/src/lib/frame.ts)      | a `MoveReport` as timed frames, a reaction's wave as one (`reactionStep`); `restingFrame`                        |
| [rules-text.ts](../web/src/lib/rules-text.ts), [online-text.ts](../web/src/lib/online-text.ts) | the words of the rules and of online play                                                              |
| [cell-label.ts](../web/src/lib/cell-label.ts)                                       | a cell's accessible name (`cellLabel`): where it is, what it holds, and whether in a preview                    |
| [players.ts](../web/src/lib/players.ts)                                             | player identities: a colour and a glyph each [`player-identity` tag](../web/src/lib/players.ts)                  |
| [App.svelte](../web/src/App.svelte)                                                 | the page: start screen or game screen                                                                            |
| [download.svelte.ts](../web/src/lib/download.svelte.ts) | a download's progress for a bar: `createDownloadTracker` (`current`, `follow`), `shareOf`, `followUnlessCached` (no bar for a response the service worker answered from its store) |
| [sw/offline.ts](../web/src/sw/offline.ts) | the service worker's logic over injected caches and fetch: `createOffline` (`install`, `activate`, `respond`), the cache names, `parseMessage`; [sw/sw.ts](../web/src/sw/sw.ts) wires it to the worker's events |
| [sw/precache.ts](../web/src/sw/precache.ts) | which files of a build are precached and which stored on first use (`classify`), for the `offline` plugin |
| [sw/retire.ts](../web/src/sw/retire.ts) | the kill switch: a worker that deletes the app's caches and answers nothing |
| [board/BoardView.svelte](../web/src/lib/board/BoardView.svelte) | the board, agnostic of engine and turns, a frame faded or not, controls floating over it; for the analysis mode its coordinates (`coordinates`), moves suggested as ghost chips with rank badges (`suggestions`), the cells lit from the panel in their mover's colour (`hinted`), the cell pointed at reported (`onpoint`: hovered by a mouse or a pen, or focused from the keyboard) and a finger's taps (`ontap`); for a review the move played from the position marked (`played`); [CellFace](../web/src/lib/board/CellFace.svelte) draws one cell |
| [Review.svelte](../web/src/lib/Review.svelte), [AdvantageChart.svelte](../web/src/lib/AdvantageChart.svelte) | the review of a finished game: the board, the scrubber with the move played and its rating, the chart of the advantage (a WAI-ARIA slider), the panel, and the summary at the end |
| [AnalysisPanel.svelte](../web/src/lib/AnalysisPanel.svelte) | the analysis panel: the tree drawn left to right on a canvas that pans and zooms, as a WAI-ARIA tree, the trail, whose outcomes they are ("for you"), the end rule and the study's progress, and the strip of the selected card under the tree; Play buttons on your moves unless `offersPlay` is false (a review); [TreeCard.svelte](../web/src/lib/TreeCard.svelte) draws a node, [board/MiniBoard.svelte](../web/src/lib/board/MiniBoard.svelte) its mini board |

The other components are [Start](../web/src/lib/Start.svelte), [Toolbar](../web/src/lib/Toolbar.svelte),
[Scoreboard](../web/src/lib/Scoreboard.svelte), [GameOver](../web/src/lib/GameOver.svelte),
[Invite](../web/src/lib/Invite.svelte) (the link in a narrow field, then a Share button ("Share
link", the `share` icon) only where the browser has `navigator.share` (`shareable` in
[share.ts](../web/src/lib/share.ts), read once when the module loads), a copy button ("Copy link",
which shows "Copied" for 2 s in its icon and tooltip, while a visually hidden status says "Link
copied" wherever the focus is), a QR button that toggles the code of the same link, shown by default,
and the seats; Share opens the share sheet with the title "Chain Reaction" and the link, and no
text; `shareOutcome` turns its promise into `shared`, `cancelled` (an `AbortError`: the player
closed the sheet), `busy` (an `InvalidStateError`: a sheet already open) or `failed` (anything
else), and only `failed` does something, the copy button's copy with its feedback (or, without a
clipboard, the link's field focused and selected); the focus that Invite is given goes to the copy button; its
buttons' darker edge on hover applies only where the device hovers (`@media (hover: hover)`); the seats are listed, your own marked "You" with a person icon, as in
the Scoreboard; the code is the hosting mode's `qr`, computed once by `qrMatrix` when the game
is opened, or none if the link fits in no code; [QrCode](../web/src/lib/QrCode.svelte) draws it
as one SVG path with [qr.ts](../web/src/lib/qr.ts): dark modules on white with a 4-module quiet
zone in both themes, named "QR code of the join link"), [OnlineStatus](../web/src/lib/OnlineStatus.svelte),
[Notices](../web/src/lib/Notices.svelte) (problems in a line each, each with a Dismiss button:
online play's, in OnlineStatus, and the saved game's, on the start screen and the game screen; its
live region, a `log`, comes with its screen, out of the flow while empty, and shows its lines only
once it has been in the page for `SETTLE_MS` (100 ms), so that every line, even one reported
before the screen showed, is added to a region already there and announced (a line still open is
announced again on the next screen); a Dismiss that takes the focus with its line moves it to the
next line's Dismiss (the last line's, if it was the last), or, with no line left, calls
`onfocuslost`: the start screen focuses its likeliest choice, the game screen its board),
[DownloadBar](../web/src/lib/DownloadBar.svelte) (a native `<progress>`, indeterminate without a
share, named "Downloading online play"),
[Glyph](../web/src/lib/Glyph.svelte) and [Icon](../web/src/lib/Icon.svelte) (with
[icons.ts](../web/src/lib/icons.ts)). Their words come from rules-text.ts and online-text.ts, which
switch exhaustively over the interface unions. A `CellFace` has threshold − 1 slots (the most chips
a stable vertex holds), shows an unstable vertex's count in a burst, and a ghost chip on hover
(only where the device hovers, `@media (hover: hover)`) and keyboard focus.

**Wiring.** [main.ts](../web/src/main.ts) wires the play and the match in a circle: `createPlay`'s
`restart` callback calls `match.newGame` and returns whether the engine started the game (a
rejected setup sends a local mode back to the start screen, so that no mode is left over a game it
did not start), and `createMatch`'s `seat` calls `play.source(player)`,
which is `online.source(player)` in an online mode, the computer's source for every player but your
seat against the computer, and `local.source` otherwise. That is how a mode picks the move source;
the match loop is the same for every mode. main.ts also creates the computer (`createComputer`)
and passes it to `play`, with `drawGameSeed` and `drawGameId`, the previewer (`createPreviewer`), with
`game.preview`, `local.pick` and `local.request`, and the analyst (`createAnalyst`, with its own
worker's `workerConnect`), which it passes to `App`, with the review's `reviewer` (an analyst and a
rater, `createRater`, each with a worker of its own, also analysis.worker.ts) and `replay`, and
the saved game's `lastGame`, `keepGame` and `presence` (see [saved games](#saved-games)). Each game against the
computer has its own worker, started at the computer's first move; `play` stops it
(`computer.stop()`) whenever it leaves a game for another mode, a new game or the start screen.

**Updates.** main.ts registers the service worker (`./sw.js`) after mounting the page, only in
a build, only if the browser has service workers and only if the page's path starts with
`/chain-reaction/` [`sw-scope` tag](../web/index.html): `vite preview` serves the build at the root
of port 4173, shared with other projects, where the worker's scope would be theirs too, so a local
check of the worker goes through `nix run`. A failed registration leaves the page as it would be
without one. A newer build installs and waits: nothing reloads the page by itself, and otherwise
the browser moves to it once every tab of the app has closed. The updater (`createUpdater`,
[update.svelte.ts](../web/src/lib/update.svelte.ts)) is fed `installed` when a worker finishes
installing (`controlled` if the page has a worker; a first worker, on an uncontrolled page, offers
nothing), `controllerChanged` on `controllerchange`, with `safe` = `reloadSafe(play.mode)`
(play.svelte.ts: true only on the idle start screen, `start` or a failed open, and false while a
game is being opened), and `apply` when the player presses the update button. Its `step` is total:

| state \ event | `installed(false)` | `installed(true)` | `apply` | `controllerChanged(true)` | `controllerChanged(false)` | `timedOut` |
| --- | --- | --- | --- | --- | --- | --- |
| `current` | `current` | `waiting` | `current` | `superseded` | `superseded` | `current` |
| `waiting` | `waiting` | `waiting` | `applying`, skipWaiting | `superseded` | `superseded` | `waiting` |
| `waiting`, asked | `waiting` | `waiting` | `applying`, skipWaiting | `reloading`, reload | `superseded` | `waiting`, asked |
| `superseded` | `superseded` | `superseded` | `reloading`, reload | `superseded` | `superseded` | `superseded` |
| `applying` | `applying` | `applying` | `applying` | `reloading`, reload | `superseded` | `waiting`, asked |
| `reloading` | `reloading` | `reloading` | `reloading` | `reloading` | `reloading` | `reloading` |

skipWaiting posts `{ kind: "skipWaiting" }` to the registration's worker waiting at that moment,
never one kept from before, and gives it 3 s (`APPLY_MS`) before `timedOut`, which offers the
button again but remembers the press (`waiting` with `asked`): the old worker may hold the new one
back past 3 s while it finishes storing the network's module, and when the new one takes over, the
press still counts if a reload is still safe. A newer build installing meanwhile forgets it (that
one was never asked). `superseded` is a page
another worker took over (another tab updated, or the kill switch): its build's files may be gone,
so the update is offered again, and pressing it reloads. The start screen shows the update button
(the `update` icon, an arrow up in a circle, and the word "Update", named "Update to the latest
version", disabled and `aria-busy` while `applying`) beside the title, or under it on a screen too narrow for both, while `offersUpdate` (`waiting`, `superseded`, `applying`) and `reloadSafe` hold;
so a reload happens only after the player's press, and never in a game, a review, an online
session or while a game is being opened. When the page is shown again (`visibilitychange`, or
`pageshow` from the back/forward cache), main.ts asks the registration to look for a newer build
(`registration.update()`).

`loadEngine` (engine.ts) awaits the module's initialisation (top-level await, hence
`build.target: es2022` in vite.config.ts). It throws if `setupLimits().players.max` exceeds the 6
identities of players.ts (Okabe–Ito colours, `--player-0` to `--player-5` in app.css, with a glyph
each). It parses the kept setup with `parseSetup` against `defaultSetup()` and silently keeps the
default game if the engine rejects it.

**The match loop.** `createMatch({ game, seat, motion, sleep?, shown? })` keeps the view, the frame shown and
a `Phase`: `awaiting { player, legal }`, `animating { report }` or `over { end }`. While the status
is `toMove`, it asks `seat(player)` for a vertex with a `MoveRequest` (the game's setup, its
history, the view, the player and the legal vertices), calls `game.play`, asks again on a
rejection, and on success animates the report and rests on the engine's final board. The match
keeps the history: the moves the engine took, in order (`history`), and the player who made each,
as its report says (`movers`). `newGame(setup, history)`
restarts the engine (a rejected setup leaves the game in progress), aborts the previous loop,
replays `history` without animation up to the first rejected move, and starts the loop; a move that
arrives during that replay cuts it short. `main.ts` never calls `match.start()`: the loop starts
when a mode calls `newGame`. The clock `sleep` and the page's visibility `shown` (by default
`pageShown`, on `document.hidden`) can be injected, as the tests do.

**Animation.** `timeline(report, motion)` makes one step for the placed chip (150 ms; 400 ms with
reduced motion) and one per wave (max(60, 300 · 0.85ⁱ) ms; 400 ms reduced), cut to the longest
prefix within 5 s (`MOVE_CAP_MS`), and always ends on the engine's final board. Escape, the
toolbar's Skip button or a click anywhere on the board skips the animation; the toolbar and the
game-over banner replay the last move. Skipped, eliminated and out marks of a move are shown when
its animation ends.

**The reaction** of an endless move ([design](design/endless-animation.md)). Each playback (`show`)
has its own skip controller and two parts: `animate` plays the timeline and rests on the final
board, where the phase becomes `over` and the banner shows, as after any last move; `show` settles
then, so the loop of turns ends. If the move is endless, motion is full and nothing stopped it,
`react` then asks `game.reaction()` for a fresh cursor and shows its waves one at a time
(`reactionStep`: each for `REACTION_WAVE_MS`, 400 ms, a steady pace slower than any wave of a move
and longer than a fired vertex's 320 ms flash), waiting for `shown` before each, until the
playback's signal aborts or `motion()`, asked again before each wave, is no longer full; then it
frees the cursor. It is a loop,
not a recursion, so that it holds nothing per wave. `playback`, which the next move awaits after
aborting it, covers both parts; `match.reacting` says whether a reaction is shown. Skip, Escape
and a click on the board (enabled while `animating || reacting`) abort it and leave its current
board; Replay aborts it and plays the move again, with a new reaction after; `newGame` aborts it
with the game. App.svelte also skips whenever the start screen shows, since Home does not abandon
the game. With reduced motion there is no reaction, and asking for it during one stops it on its
current board. While it goes on, App.svelte frames the board in the mover's colour (`--accent`,
which the flash of a fired vertex is drawn in; the phase is `over`, so there is no current player)
and gives the board `spoken`, the contents of the final board, which the cells' accessible names
then describe, so that a focused cell is not announced again at every wave. Escape skips only if no
popover is open (`:popover-open`): an open popover (the end rule, the invitation) takes it instead.
Online, each peer shows the same waves from its own engine; the protocol does not change.

**The reaction preview** ([design](design/reaction-preview.md)). The board's picks go to
`previewer.act({ kind: "pick", vertex })`, not to the local seat. `act` in
[preview.ts](../web/src/lib/preview.ts) is pure: given the preview shown, the action (`pick`,
`explode` or `cancel`), whether the option is on, the local seat's request and `trial` (the
engine's `preview`), it returns the preview shown after it and the move to make, if any. A pick
does nothing unless the seat waits for a move and the vertex is one of its legal ones; then, with
the option on, the move is previewed if it `spreads` (a wave fires a vertex other than the one
played), and otherwise, or with the option off, made at once. Explode makes the move previewed,
Cancel drops it, and a legal pick drops it and picks that cell (the same cell is previewed again;
a pick that is not legal leaves it). A preview holds the request it answers, and is shown only
while it is the seat's request (`current`), so it vanishes when the game moves on, is abandoned or
the seat stops waiting (online, a lost connection). A move is made by `local.pick`, so the
computer's moves and remote players' moves, which never reach the local seat, are never previewed,
and online nothing is sent until Explode; the match then plays the move through `game.play`, which
reports what the preview showed. `createPreviewer`
([previewer.svelte.ts](../web/src/lib/previewer.svelte.ts)) plays a preview's `timeline` (the
full-motion steps, the same as a move's) into its own `frame`, or with reduced motion shows its
final board at once; it holds on the final board, which for an endless move is its declared end, and
starts afresh with each preview. While it plays, `animating` is true and `skip()` jumps to that
final board. Its `enabled` is the start screen's option. App.svelte shows `previewer.frame` instead
of `match.frame` while a preview is shown (only in the `awaiting` phase), with the board `faded`
(chips at 55 % opacity, the owners' tints and the full cells' borders lighter); the scoreboard keeps
the real counts. A faded board's name is "Board, preview", and its cells' names (`cellLabel` in
[cell-label.ts](../web/src/lib/cell-label.ts)) end in ", in the preview"; App gives the board
`spoken` = `spokenOf(preview)`, the contents of the preview's final board, so the names describe the
preview's outcome, steady during its animation. BoardView floats the controls (`floating: { anchor,
controls }`) in a holder beside the grid, which holds only rows: `floatOver` places them under the
cell, or over it when there is no room under it, or beside it (right, then left) on a board too
short for either, and on the cell only when there is no room around it; kept 6 px inside the board's
edges, measured again whenever the holder or the controls are resized; only the controls take
clicks, so a click around them reaches the cell beneath. They are two round 44 px icon buttons with
tooltips, Explode (in the mover's colour) and Cancel. The focus moves to Explode when a preview
starts and back to the board when it ends, if nothing else took it. While a preview is shown, the
keys are `previewKey`'s ([preview.ts](../web/src/lib/preview.ts)): Escape cancels it, Enter or Space
makes it unless a control has the focus, and a repeated Enter or Space (a held key) is blocked with
`preventDefault`, so that the key that picked the cell, held, does not press Explode once it has the
focus. While the preview plays, the toolbar's Skip button (`stoppable` is `running || previewing`)
skips it to its final board; a click on the board does not, since it picks a cell (the board's
click-to-skip is enabled only while the match's animation or reaction runs, `running`). Replay
cancels the preview, and so does the start screen. In the analysis mode a preview lights its move's
card in the panel, as a cell hovered does: App gives the panel `lit` = the preview's vertex, or else
the cell pointed at, while the panel is live; so a finger, which does not hover, sees the card of
the cell it tapped.

**The analysis panel** ([design](design/analysis-mode.md)). In the analysis mode (a `computer`
mode whose `display` is `analysis`), App.svelte shows `AnalysisPanel` beside the game, and an
`$effect` calls `analyst.show({ setup, history, viewer })` with each new request of the local
seat, so that a study starts for every position you are to move in;
`analyst.show` sends the analysis worker a `study` message with the position, numbered, and a
budget of `ANALYSIS_MS` = 1000 ms. The worker
([analysis.worker.ts](../web/src/lib/analysis.worker.ts), whose logic is
`createAnalysisServer` in [analysis-server.ts](../web/src/lib/analysis-server.ts)) holds one
`Study` at a time (a new study frees the last) and works in tasks scheduled with `setTimeout(0)`,
so that the page's messages are heard between them: an expansion waiting, if any (`expand` with
`EXPAND_MS` = 300 ms for all the depths it tries), and otherwise one more step (`nextDepth` with the time left of the
study's budget). Each task posts its answer at once (`depth` or `expanded`, with the study's
number); deepening stops at `outOfTime`, `finished` or an exact step. A step cannot be interrupted
once it runs, but it is bounded by the time left, so a study stopped (`stop`, or a new `study`)
ends within that time; a study whose engine loads after a newer one was asked is dropped.
`analyst.freeze()` when the request goes (you moved, or the game was abandoned) sends `stop` and
forgets the position, so its tree stays as it was and its late answers are ignored (they carry an
old number); `analyst.stop()` terminates the worker when the page leaves the mode. The analyst
keeps the positions the study reported in a plain map (each comes once and never changes) and
merges each answer into the tree with `fromRanking`, which turns a ranking into the node's
children and, for each node along each move's line, the one child the line gives it. The tree
([analysis-tree.ts](../web/src/lib/analysis-tree.ts)) holds, by path of moves from the position,
the children of each node (`waiting`, `ranked { mover, moves, source }` or `failed { message }`,
where `source` is `ranking { steps }` or `line { from }`, and each `MoveView` has its score,
board, `next`, `effect`, `line`, `spread` and `tie`, the index of its run of equal scores), the
study's `steps`, the nodes expanded, those showing all their moves rather than the best 5
(`BEST`), the nodes whose every move the player asked for (`wants`: expanded, shown all or
focused), those asked for and not answered (`pending`), the study's steps when each node was
last asked for (`tried`), and the focus (the node shown as the root). `answered` records a node's
children (a ranking drops the line children its node gave before; a ranking of the origin sets
`steps`, and drops the moves of the nodes not expanded that come from a shallower step or an
earlier position, with the lines they gave, so that the new lines show through them); `lined`
records a line's child unless the node is ranked or has the line of a nearer ancestor.
`wanted(tree)` is the first node below the origin, in the panel's order from the origin, that is
expanded and open, not pending, not asked for since the study's last step, and whose moves are
unknown, or are wanted and known only from a line or from a step shallower than the study's: so a
node expanded is asked again once after each deeper step, even if its answer comes back shallower
(the worker ran out of time first), which never holds up the nodes after it; what is known stays
shown meanwhile. The origin is never asked for: the study's steps rank it. The analyst asks for
one node at a time.
A node not expanded shows only its first move, the one its line expects, so each candidate's
expected line is drawn as one long branch and alternatives branch off it; an expanded node shows
its best 5 entries, a run of equal moves as one entry ("3 equally good moves") until it is
opened (`shown`). `answered` ignores an answer about another position, and merges with
structural sharing: a move whose score, line, spread and board did not change keeps its object,
so the cards that show it are not drawn again. A failure of the worker (or a message it cannot be
sent) is shown in the panel and gives the worker up; nothing more is asked until the next
position, which starts a new one. The commands (`expand`, `collapse`, `showAll`, `openTie`,
`closeTie`, `focus`) change only the tree, never the game.

The tree follows the game without starting again: App.svelte, once the board has drawn a move
(after the next frame, so that the panel's work never delays the board's answer to a click),
calls `analyst.played(moves)`, which re-roots the tree at the node the moves lead to (`reroot`):
what is known below it is kept, marked `earlier` (shown faded) until the next study replaces it,
its decided scores ("wins in 5") counted from the new position, and the positions the study
reported are re-keyed from there; a position not in the tree starts
from nothing. The root's mini board (`origin` in App.svelte) is taken at the same moments.

**Undo** ([design](design/analysis-mode.md), the *Undo* bullet). In the analysis mode only, the
toolbar has an Undo button ("Undo your last move", the `undo` icon), and Ctrl+Z or Cmd+Z
(`isUndoKey`, once per press, not in a text field) does the same; on a layout whose key there is not
ASCII (Cyrillic, Greek), the key where a US layout has Z (`code` `KeyZ`). `undoneLength(match.movers, you)`
is the number of moves before your last one, after which you were to move, or undefined before
your first move, which disables the button. App.svelte's `undo` cancels a preview, skips the
animation in progress (your own move's, the computer's, or the reaction behind the banner), and
calls `play.rewind(setup, history.slice(0, left))`, which in a `computer` mode calls
`computer.cancel()` (a worker with a request in flight is terminated, its search with it, and the
next request starts another; an idle worker is kept; the fault is forgotten) and `restart`, that
is `match.newGame(setup, history)`: the engine restarts and replays the moves left without
animation, so the board is exactly the earlier position, and a game that had ended is open again.
The mode, and so the seed and the analysis, stay. App.svelte marks the rebuilt game's last move as
followed, so that the panel does not take the replayed moves for new ones; the new request of the
local seat then calls `analyst.show`, as for any position. The analyst keeps a trail of the trees
of the positions it moved on from (each as it was when left, with the positions its study
reported), and when `show` comes with a history that is a prefix of its origin's in the same game
(setups compared by value, since the rebuilt game's setup is a fresh object) and view, it takes
that position's tree off the trail, dropping the later ones, and shows it again with `revisit`:
everything known marked `earlier` until the new study replaces it, with what was expanded and
opened, the focus back on the origin and the steps from 0; a position it no longer has starts from
nothing. The panel, whose base changed, zooms back out to the root, and the cards it still has
slide to their places. The live region says how many moves went back and the move to be made next
(`undoneAnnouncement`, "Took back 2 moves, back to move 4."), before whose turn it is, until the
game moves on, so that each undo in a row is heard; an undo that disables the Undo button (back at
your first turn) moves the focus to the board. There is no redo.

The panel ([AnalysisPanel.svelte](../web/src/lib/AnalysisPanel.svelte)) draws the tree left to
right on a canvas: the position (the root, "Now") at the left, your moves in a column to its right,
the replies further right. `outline` ([tree-outline.ts](../web/src/lib/tree-outline.ts)) lists the
items in order (moves, runs of equal moves, "show all"), each with its level, place and parent;
`layout` ([tree-layout.ts](../web/src/lib/tree-layout.ts)) places them, each node level with its
first child so that a line is straight, and draws the branches as curves in the mover's colour,
thicker for better runs (`branchWidth`). Each card ([TreeCard.svelte](../web/src/lib/TreeCard.svelte))
shows the board after the move in miniature ([MiniBoard.svelte](../web/src/lib/board/MiniBoard.svelte):
the paths of `miniBoard` in [mini-board.ts](../web/src/lib/mini-board.ts), one per kind of mark and
player, not elements per cell, remembered per board), the mover's glyph, the cell's name
(`cellName`), what the move does (`effectText`: "captures 5", "sets off 3 explosions", "endless!"),
how it compares with the best move there for its mover (`relativeText`: "best", "−1½ chips",
"wins in 2", with a crown, or a broken one when the mover loses), and the outcome as a tug-of-war
bar between you and the others ([outcome-bar.ts](../web/src/lib/outcome-bar.ts): a knob at the
score's lean, a bracket over the spread of the replies when measured; full for a decided outcome),
with the scores as its tooltip, in chips like the rest of the card (`outcomeText` in
analysis-text.ts: "For you: 3½ chips behind · replies from 5 chips behind to even"). A closed
run is drawn as stacked cards showing its first move, with that move's spread; its accessible name
says whose moves they are, how many, how good and the outcome, and names its first 3 cells. The
cards are keyed by the moves from the start of the game, a closed run by its first move (so a move
that comes to lead a run keeps its card), so a card keeps its element when the tree is re-rooted
or deepened and slides to its new place (CSS transitions on the cards, the branches and the view,
off with reduced motion); a new card fades in, and a card that goes is removed at once, so that no
two cards ever overlap. Only the cards within 200 px of the view (and the one with the tab stop)
are drawn. The view (`View`: a translation and a scale) pans by dragging, the wheel, two fingers,
and the arrow keys on the empty canvas, and zooms with Ctrl and the wheel, a pinch, + and −, and
two buttons (beside the tree element, not in it, as are its notes); `kept` stops the drawing from leaving it. Expanding a node brings it and its moves
into view by the least move (`revealing`), focusing one (F, a button on the card, or the strip's
Focus) centres it
(`centredOn`) with a trail of crumbs back to "Now", and a move on the board brings the view back to
the root. Tapping a card plays its move's reaction on its mini board (the frames of `timeline`,
from `rehearse` in [engine.ts](../web/src/lib/engine.ts), which replays the moves on a game of its
own) and expands or collapses it. On your turn each of your moves from the position has a Play
button (the explosion icon, in your colour; P on the keyboard), which makes the move as a click on
the board does, minus the reaction preview (`previewer.act({ kind: "cancel" })`, then
`local.pick`); so does each closed run of them, which plays its first move, the one the search
orders first among equals (`playOf`). The header says whose outcomes they are (the viewer's glyph
and "for you"; "Outcomes for vermilion circle" to a screen reader), the end rule the scores assume and the
study's progress (`progressText`: "looking 4 moves ahead", with a spinner while it deepens). A
card's hover look (the lit look, an open run's head's or "show all"'s darker edge, the Play button's
growth, the Focus button's appearing) applies only where the device hovers, `@media (hover:
hover)`, since a tap leaves a hover behind; where the pointer is coarse (a finger) the cards' own
Play and Focus buttons (28 px) are hidden, and the strip's take their place.

Under the tree, the strip shows the selected card, the one with the tree's tab stop (the first
item until a click, a tap or the keyboard chooses another; `selected`), for a move or a run but not
a "show all": the mover's glyph (its name, to a screen reader: "Vermilion circle at") and its
cell's name, or a run's cells (two lines at most, which scroll), what its outcome bar's tooltip says (`outcomeText`, the same words), and buttons at least
`--tap` high: *Play c4*, which plays the move (a run's first) as the card's Play does, when the card
offers one (hidden outside your turn, as the cards' are), and *Focus*, which focuses it as the
card's does, for a move that can be expanded. The tree and the strip share an area whose least
height, 12rem, is what the tree alone had, so that the strip takes its height (at least 54 px with
a button: 44 px, 4 px of padding above and below and the border) from the tree's canvas rather than
adding to the panel's.

The canvas is a WAI-ARIA tree over the same cards, with a roving tabindex (`keyAction`: Up, Down,
Home, End, Right expands or opens a run or goes to the first child, Left collapses or closes a run
or goes to the parent, Enter toggles or shows all, F focuses, P plays). When the items change (a
command, an answer, a move on the board) and the card with the keyboard focus goes, `refocus` says
where the focus goes: to the item now in its place, or after a move to the first item, or to the
canvas while there is none; a card drawn anew (a run opened) takes the focus back. Clicks, keys,
hovering and focus are handled by delegation on the canvas, through each card's `data-id`.

Board and panel are linked both ways. Hovering or focusing a card lights its cell on the board
(`hinted`, a `Hint`: in the colour of the player who makes the move, with its ghost chip if that
is the player to move; a run lights all its cells). A tap on a card focuses it (the browser's
mousedown comes after the pointer has left), so its cell stays lit while the card keeps the
focus, the card the strip shows: the touch form of the hover, which ends when the focus leaves
the tree, where a mouse's ends when the pointer leaves the card. Hovering a cell of the board
with a mouse or a pen, or focusing it from the keyboard, reports it (`onpoint`; a gap between cells
keeps the last cell, and only leaving the board, or the keyboard's focus leaving it, reports none),
and the panel lights the card of that move from the position (or its run) and brings it into view;
so does a move previewed. A finger's touch is no hover (its `pointerType` is `touch`) and reports
nothing, so that a tap leaves no card lit as by a hover (only a preview, or in the review the tap
itself, lights one), and a playable cell's accent edge and ghost chip on hover apply only where
the device hovers (`@media (hover: hover)`); focused from the keyboard, it shows its ghost chip
anyway. The panel follows `onpoint` a frame late (after the next paint), so that its work never runs in the board's answer to a click, which unsets it as the turn passes;
the view stays while the pointer is on the board, and goes back 350 ms after it has left. In the
analysis mode the board shows its coordinates along its top and left edges (`columnName`,
`rowName`, the names the cards use, on square and hexagonal boards alike), and, while you are to
move and no preview is shown, the moves `suggested` glow as ghost chips with the rank of their run
(whole runs of equal moves only, at most 5 moves); when the best run alone is longer, each of its
moves has a small dot instead, unranked, with no glow or ghost chip (so that it cannot be taken
for a chip), which shows the worse moves; when every move
is as good, nothing glows. The badges and glows take no clicks. While you
are not to move (`live` is false: the computer thinks, an animation plays, or the game is over),
the panel keeps the last tree, dimmed and `inert` (applied once the board has drawn the frame, so
that dimming never delays a click), without the Play buttons; the header, with its collapse button,
stays usable. The panel's updates are not announced by the live region. On a wide screen (from
48rem) the page is a grid with the panel in a column about a third of the width; on a narrow one
the panel is below the board, 45 % of the viewport high while open, and a button collapses it.

Measured in headless Chrome on a 9x6 board in the middle of a game with a tree expanded about a
dozen nodes (production builds, 4 moves each): the first build's panel had about 86,000–113,000
elements (a thumbnail drew every cell as elements, and every row was drawn), so a click on the
board took 216–266 ms of main-thread work and an analysis update up to 165 ms; the drawn tree
has about 300 elements, a click takes 8–16 ms with its frame (12–13 ms without the panel, a rare
first click up to 27 ms), and an update 3 ms (median) to 7 ms. With the CPU throttled 4 times (a
mid-range phone), a click on a cell hovered for a moment took 14–33 ms (median 31 ms) while the
panel followed the pointer in the click's task, and takes 15–18 ms (median 16 ms, 6 clicks) since
it follows it a frame late; an update then takes about 10 ms (median) to 20 ms.

**The review of a finished game** ([design](design/analysis-mode.md), *Analysing a finished
game*). The game-over banner has an *Analyse* button ("Analyse the game", the `analyse` icon) in
every mode. App.svelte's `analyse` cancels a preview, stops the reaction behind the banner and
calls `play.review(finished, you)` with the `Finished` game of [review.ts](../web/src/lib/review.ts)
(the match's setup, `history`, `movers` and the end) and the player here: yours against the
computer, the seat the session reports `here` online, none in hot-seat play. The mode becomes
`review { game, you, back }` through `attempt`, as any change of mode does: an online session is
closed, so that nothing more is sent (in headless Chrome the relay's socket closed within 100 ms,
and nothing was sent while reviewing), and the computer stops. `back` keeps a hot-seat or computer
mode, which the toolbar's *Back to the game* (`play.leaveReview`, the `dismiss` icon) restores: the
match, untouched, still holds the finished game, and its banner shows again. App.svelte shows
[Review.svelte](../web/src/lib/Review.svelte) instead of the game screen, keyed by the mode so that
each review starts afresh. Its toolbar is the Toolbar without Replay and Skip: Home, *New game*
(the same setup in the same mode and display; none in an online review) and the end rule.

Review.svelte replays the game once through the engine (`replay` in engine.ts, on a game of its
own) for the board before each move and at the end: n moves give n + 1 positions, the last the
end. `selected` is the position shown, the first at the start; the step buttons (first, previous,
next, the end), ←, →, Home and End (`reviewKey`, heard on the window, but not while a popover is
open, nor for a key already taken (`defaultPrevented`), nor for one whose target is in a field, the
board (`[role=grid]`), the tree (`[role=tree]`) or anywhere in the analysis panel (`.analysis`),
whose buttons and tree have keys of their own) and a click on the chart (`columnAt`) change it,
within the game (`stepped`).
The board shows the position (`restingFrame`, the move before it marked as usual) with its
coordinates, framed in the mover's colour, the move played from it marked (`played`: a dashed ring
in its mover's colour with the mover's ghost chip, and its cell's name ends in ", the move
played"), and takes no picks. The panel is AnalysisPanel with `offersPlay` false (no Play buttons)
and `live`, driven by an analyst of the review's own, which `show`s each position selected with
its mover as the viewer, so that its outcomes are that player's; the hints on the board and the
link between board and panel work as in the analysis mode, and a finger's tap on a cell (`ontap`)
lights its card until the next tap on the board (the same cell again lets it go) or step, while no
cell is hovered (`lit` is the cell pointed at, or else the one tapped). At the end the panel gives way to a
summary (`summaryOf`): each player's moves rated and best, and their 3 worst (by `severity`, a
decided outcome thrown away above any chips), each a button that goes to it.

The rater ([rater.svelte.ts](../web/src/lib/rater.svelte.ts)) rates every move, in its own worker:
one study per position, for its mover, of `RATING_MS` = `ANALYSIS_MS` (so that a rating and the
panel's study of the same position usually reach the same depth, where their scores agree), one
position at a time, the one selected first if it is not yet rated, then the first not rated
(`nextToRate`). Each step judges the move played (`judged`): the run of the ranking it is in,
against the first run, so the move and the best are valued by the same search at the same depth
(`compared`: the only move, best, chips given away, a win missed, a slower win, a loss walked into,
a sooner loss). A rating shows at the first step and settles when the study stops (out of time,
finished, or an exact step); a study that stops with no step, or is rejected, leaves its move
unrated with the reason. A failure of the worker is shown, and nothing more is rated until the next
review. Where a move's rating stands (`standingOf`, from its mark and the worker's failure) is
rated, pending (a spinner, "rating…"; "not yet rated" in words), or unrated (a warning and the
reason; "not rated" in words): a move the worker failed before reaching is unrated ("It was not
rated."), not pending, since nothing more will rate it. The chart ([AdvantageChart.svelte](../web/src/lib/AdvantageChart.svelte), `chartOf`) has a
column per position, the position's value (the best score for its mover) through `lean` and
`scaleFor` of outcome-bar.ts: with two players a tug of war, up for the chart's player (you, or the
first player in hot-seat play) and down for the other, a value turned to the chart player's side
(sign changed, wins and losses swapped) when the other was to move; with more, each column is the
advantage of the player to move, up or down, in its colour. The last column is the result, and a
position not yet rated is a faint tick. The chart is the review's WAI-ARIA slider: its value is the
position, and its value text (`reviewStepText`: "Move 5 of 23: Vermilion circle played c3, gave
away 2 chips; best was b1.") is also the review's live region. Above the chart, the move played,
its rating (`ratingText`: "best" with a check mark on the mover's colour, "−5 chips", "missed a win
in 3") and the best move's cell; below it, "Rating the moves: 7 of 23" until every move is rated.
The focus goes to the chart when the review opens, and when what held it goes (`keepFocus`): a
step button that its step disables, at either end of the game, or a summary entry, gone with the
summary once its move is selected. On a narrow screen (under 48rem) the review stacks the bar, the
moves' card (compact there: the chart 40 px high, not 52), the board and the panel or summary; the
board's stage keeps at least 30% of the height (`min-height: 30dvh`, and `.play` keeps its content's
height), the panel (`flex-basis: 45dvh`) gives way down to that, and the summary takes what it
needs up to 45dvh and scrolls. At 360 × 740 a 6 × 6 board is 222 px high, at the first move and at
the end, with the panel 264 px while the moves are rated and 284 px after (room for its tree's 12rem,
which the strip shares, either way while no card is focused; a focused card's trail, one row of crumbs, then spills below
the panel: `phone-layouts`); without the stage's share it was
117 px, and 69 px at the end. Nothing in the review changes the game record; its analyst and rater
stop, with their workers, when it is left.

**The page.** App.svelte derives what it shows from `match.phase`. The board takes picks
(`playable`, through the previewer) only while the phase is `awaiting` and the local seat has a
request; so not while the
computer thinks, when the scoreboard shows the computer's player to move. Online and against the
computer, the scoreboard marks each seat (`play.seats`): here, remote, open or the computer. Against
the computer, its fault, if any, is shown under the bar as an alert (`faultText`). The player shown
as current is the one to move, or the mover while animating. A visually hidden live region
announces moves, skips, outs, whose turn it is ("Blue (the computer) is thinking." while the
computer thinks), that a move is previewed ("Preview of row 1, column 1."; nothing about its
captures), how many players are still awaited, the end (`endAnnouncement`), and, in the analysis
mode, how many moves an undo took back (`undoneAnnouncement`). The review has a live region of its
own (see *The review of a finished game*).
The focus is moved explicitly: to the board after Hot-seat, Against the computer and Analyse
against the computer, after the
game-over banner and when the lobby goes; to Explode when a preview starts, and back to the board
when it ends, if nothing else took it, and back to Explode after the toolbar's Skip skips a preview
(the button, disabled, drops it); to the board after an undo that disables the Undo button, if
the focus was on it (or on nothing); to the invitation once hosting opens; to the review's chart
when a review opens, and when a step button or a summary entry that held the focus goes (disabled,
or unmounted), and to the banner's New game when it goes back to the game; to Against the
computer on the start screen. An
`$effect` keeps the URL: `history.replaceState` with the pathname alone on the start screen, and
pathname plus `play.fragment` (a guest's `#join=<ticket>`) on the game screen. Another keeps the
start screen's setup (`keep`) while it is shown.

## The life of a move

**Hot-seat.**

1. The match sees `toMove { player, legal }` and calls `seat(player)`, which is `local.source`: a
   pending `MoveRequest` in `localSeat`. `App` offers the cells in `legal`.
2. A click or key in `BoardView` calls `previewer.act`, which previews a move whose reaction
   spreads until Explode, and then, or at once for any other move, calls `local.pick(vertex)`,
   which resolves only a legal vertex.
3. The match calls `GameHandle.play(vertex)`: the binding maps the vertex to a cell and calls the
   engine's `Game::play`, which adds the chip, stabilizes in waves and applies the end rule.
4. The binding returns `played { report }`: the waves and the new `GameView`.
5. The match plays the report's timeline into the frame, then rests on the new view and asks the
   next seat.

**Online.** One device hosts; the others join with its link. The host alone orders moves.

1. On a guest, the match asks `online.source(player)`. If the record already has a move at this ply,
   it is served. Otherwise, if the seat is this device's, the game has started, the connection is
   live and the guest has had a state since its last reconnection, the board offers a pick,
   previewed as in hot-seat play before it reaches the seat.
2. `session.submit(vertex, ply)` calls `NetGuest.play`, which runs `Guest::propose` (a trial play on
   the replica) and writes `ToHost::Move { ply, vertex }`.
3. The host's driver passes it to `Host::receive`, which checks the start, the turn and the ply and
   plays it on its `Replica` through the engine, or answers `Rejected` to the sender alone.
4. The host broadcasts `State { seats, record }` to every connected guest.
5. Each guest's `Guest::receive` extends its `Replica` (every new move replayed by the engine) and
   checks the seats; a failing state is reported as a problem and ignored.
6. `online.svelte.ts` records the new record; the move source of that ply resolves with the confirmed
   vertex; the match plays it on the page's own `Game` and animates it, as in hot-seat. A seat
   resolves only with confirmed moves, so the host's own moves (`Host::play` via `NetHost.play`)
   travel the same way. If the page's engine rejects a confirmed move, the ply is asked again and
   the source reports a `divergence` notice and serves nothing more.

A rejection or a lost connection makes the local seat pick again. The page keeps at most 5 notices.

**Against the computer.** You are in the seat you chose (the first by default); the computer plays every other.

1. The match asks `play.source(player)`, which for a computer player is `computer.source(seed)`,
   with the game's seed from the mode.
2. The source posts `{ kind: "choose", id, request }` to the worker, where `request` is the
   `ComputerRequest` of the match's setup and history, seeded by `moveSeed(seed, history.length)`,
   with `budgetMs` = 500 (`BUDGET_MS`).
3. The worker ([computer.worker.ts](../web/src/lib/computer.worker.ts)) calls `computerMove` on its
   own instance of the module, loaded by `loadComputer`, and answers `{ kind: "answered", id,
   result }`, or `{ kind: "failed", id, message }` if the module did not load or the call threw.
   It answers one request at a time, in order.
4. The source resolves with the vertex, no sooner than 300 ms after it was asked (`MINIMUM_MS`), so
   that the move can be seen, if it is one of the request's legal moves (the engine's); the match
   plays it through the page's engine, which validates it like any other, and animates it.

A request whose game is abandoned (a new game) rejects with the match's abort reason, even if its
answer came during the minimum wait, and its answer, matched by `id`, is dropped. If the engine in
the worker refuses the game (`rejected`), the worker answers a vertex that is not legal, or the
worker fails (it cannot be started or sent the request, it answers `failed`, or it raises an
`error` or `messageerror` event), the source sets the computer's `fault` (`refused`, `illegal` or
`failed`) and waits until the game is abandoned: the game stops, with the fault shown. A worker
that failed is never asked again: it is terminated, every request in flight fails, and the next
request starts a new worker. Leaving the game (New game, Home or another mode) stops the
computer: its worker is terminated, with any search in progress, its requests in flight are
dropped (they reject when the match abandons their game), and its fault is cleared, so the next
game starts without it. The page going away (`pagehide`) does not stop it: an unloaded page takes
its worker with it, and one kept in the back/forward cache keeps it, frozen, for when it is shown
again.

**The online model.** [online.svelte.ts](../web/src/lib/online.svelte.ts) works on a `Session`
(`next`, `submit`, `close`) that yields `SessionEvent`s (`state`, `connection`, `problem`,
`closed`). Its `Seat` is `here`, `remote { connected }` or `open`, mapped from the bindings'
`HostSeat` and `SeatView` by `hostSeat` and `guestSeat`; while a guest is not connected, no remote
player is shown as connected. Its `Connection` is `hosting`, `closed` or a guest's
`ConnectionStatus`. A `Problem` (`rejected`, `refused`, `notSent`, `host`, `peer`, `divergence` or
`fault`) is shown as a notice. [network.ts](../web/src/lib/network.ts) adapts the results of
`NetHost` and `NetGuest` to `Submission` (`accepted` or `refused`). A host opens each game with a
fresh key, so that each game has its own link; a guest keeps its tab's key in `sessionStorage`
(`chain-reaction/peer-key`, through `keptKey`).

## Modes and the start screen

`Mode` ([play.svelte.ts](../web/src/lib/play.svelte.ts)) is `start`, `hotSeat { game }`, `computer { game, seed, you, display }`,
`opening`, `hosting { online, link, qr }`, `joining { ticket }`, `guest { online, ticket }`,
`failed { failure }` or `review { game, you, back }`. The two local modes (`LocalMode`) carry
their game's id (`GameId`, 64 random bits in hex from `drawGameId`), drawn afresh for each game
and kept by `rewind`, a review's `back` and the save, so that the save and the tabs can tell games
apart.
`screenOf(mode)` shows the start screen for `start`, `opening` and a failed open, and the game
screen for everything else, a failed join and a review included (App.svelte shows a review with
Review.svelte). `hostChoices(players, you)` gives the lobby's seats.

- **Hot-seat**: `play.playHere(setup)` enters `hotSeat` with a fresh id, then `newGame(setup, [])`.
  The toolbar has a New game button, which starts a game of the same setup (`playHere` again, a
  game of its own), in hot-seat play and against the computer. In the online modes the
  toolbar's first button is "Leave game", and only the game-over banner has a New game, which goes
  back to the start screen.
- **Against the computer**: `play.againstComputer(setup, youPlay)` enters
  `computer { game, seed, you, display: "game" }`, with a fresh id from `drawGameId` and a seed
  from `drawSeed` (in the page, `drawGameSeed`: `crypto.getRandomValues`), then
  `newGame(setup, [])`. The setup's board, players and end rule apply as chosen. `youPlay` is a
  `YouPlay` ([you-play.ts](../web/src/lib/you-play.ts)): a seat or `"random"`. `seatOf` takes the
  seat as chosen (the first if the setup has too few players for it), or, for `"random"`, draws
  `drawSeed() % players` after the seed, afresh for each game. `play.source` gives the local seat
  for `you` and the computer's source of the game's seed for every other player, and
  `computerSeats(players, you)` marks the seats (so the scoreboard and the announcements follow
  the seat). When you are not first, the match asks the computer for the opening move at once, with
  no click. New game (the toolbar's or the banner's) calls
  `againstComputer` with the same setup and choice, so each game draws a fresh seed (and seat, if
  random); Home goes back to the
  start screen, and the game is abandoned when the next one starts. Either stops the computer
  (see [the life of a move](#the-life-of-a-move)). There is one strength.
- **Saved game**: `play.reopen(mode, setup, moves)` enters the saved mode (its id, seed, seat and
  display), then `newGame(setup, moves)`, the board shown at once without animation; against the
  computer, the computer then moves if it is its turn. See [saved games](#saved-games).
- **Analyse against the computer**: `play.againstComputer(setup, youPlay, "analysis")`, the same
  game with `display: "analysis"`, which App.svelte shows with the analysis panel (see
  [the analysis panel](#web-ui)), and with Undo, which takes your last move back with
  `play.rewind` (see *Undo* there). New game keeps the display.
- **Host online**: `play.host(setup, youPlay)` enters `opening` while the network's module loads
  (the first time) and `NetHost.open` runs with a fresh `PeerKey`, with the seat `seatOf(youPlay, players, drawSeed)` `here` and the others `open`
  (`hostChoices`); a random seat is drawn when the game is opened, from the same `drawSeed` (no
  seed is drawn: online, the host's record fixes the game). `Host` seats a joining guest in the
  lowest open seat, so with the host second the first guest moves first, and the online seat
  source asks this device only on the seat the session reports `here`. Then `hosting` and `newGame(setup, [])`. The lobby panel (`Invite`) is shown
  until the game starts, when the focus moves to the board; from then on, the invitation stays
  available, as the toolbar's Invite button (the `invite` icon, a person with a plus) and popover,
  for as long as this device hosts. The popover holds the same `Invite`.
- **Review**: *Analyse* on the game-over banner, in any of the modes above, calls `play.review`,
  which leaves the game as any change of mode does (an online session is closed); `leaveReview`
  goes back to a hot-seat or computer game, over as it was, or else to the start screen (see
  [the review of a finished game](#web-ui)).
- **Join**: a link `#join=<ticket>` ([link.ts](../web/src/lib/link.ts)) calls `play.join` before the
  page mounts: `joining` (the network's module, fetched from the start of the page, still loading,
  or its endpoint binding), then `guest` once `NetGuest.join` resolves, and the match starts from the
  host's first record. The fragment is untrusted input, read once by `joinTicket`; `joinLink` drops
  the page's query and fragment. A guest's key is kept per tab in `sessionStorage`, so a reload
  retakes its seat.

Each change of mode closes the current session and aborts the attempt in progress; a session that
arrives after its attempt was abandoned is closed. On `pagehide` the session is left but the mode
kept (on iOS, switching to an app from the Invite's share sheet may fire it and so end a hosted
game: unconfirmed, a known risk for `online-mobile`, [design](design/online-resume.md#what-fails-on-a-phone)); on `pageshow` from the back-forward cache a guest re-joins and a host returns to the start
screen. `pagehide` saves no move (a local game is saved at every move); it only confirms that the
player is in the game shown (see [saved games](#saved-games)). A failed open stays on the
start screen; a failed join shows the game screen with the error.

The start screen ([Start.svelte](../web/src/lib/Start.svelte)) shows a preview of the board (drawn
from the setup alone by `layout.ts cellsOf` and `outline`), the board kind (Classic, Random,
Hexagon), steppers for players, rows and columns, the end rule (under Fixed horizon, a *Moves*
field with the board's range beside it as text, "from <min> to <max>", which describes the field) and a *Preview
reactions* checkbox under "Advanced", and the four
ways to play, one per row: Against the computer, Analyse against the computer, Host online and,
set apart at the end, Hot-seat, with one *You play* select above the first three (one option per
seat, then Random), which all use. Above them, set apart, the saved game, if there is one: "Resume
game" or "Last game" (see [saved games](#saved-games)). Every change
goes through `setup.ts choose`, which keeps the setup _offered_: its rule is available for its
players, its board is accepted by the engine, and a fixed horizon is within the board's bounds. The
seed of a random board is drawn in Start.svelte with `crypto.getRandomValues` (`drawSeed`); a "New
random board" button draws another, and a change of size draws one again, since holes belong to
their size. A note says when a change of players made the end rule fall back. The saved game's
button, when it is offered, has the focus and the primary style; otherwise Against the computer has
them. The focus is given when the screen shows (App reads the saved game in an `$effect.pre`, so
the offer is there first); an offer that appears later, because another tab saved, does not take
it, unless the focus was lost. The button's name adds its mode's name to its words ("Resume game,
Against the computer"), since its icon is decorative. Host online is `aria-disabled` rather than `disabled` while a game is being
opened, so as not to drop the focus. The setup is kept in `localStorage` (`chain-reaction.setup`,
by [kept-setup.ts](../web/src/lib/kept-setup.ts)), never in the URL; the only URL state is a
guest's join fragment. The *You play* choice (shared by both) is kept beside it (`chain-reaction.you-play`,
`keepYouPlay` and `keptYouPlayText`, parsed by `parseYouPlay`; a missing or invalid value is the first
seat). `App` holds the choice, and `offered` shows the first seat when the players are fewer than the
seat kept (the kept value itself stays). The preview option is kept too (`chain-reaction.preview`,
`on` or `off`, by `keepPreview` and `keptPreviewText`, parsed by `parsePreview`: anything but `off`
is on, the default); the previewer holds it. Storage failures are caught everywhere (in
kept-setup.ts, by its `keptText` and `keepText`, which reports whether it kept the text).

At its foot, a quiet *Credits* button opens a popover (`popover="auto"`, a dialog named
"Credits"): the game is under the MIT licence, the icon is adapted from Bubbles by Lorc,
game-icons.net, CC BY 3.0 (the licence asks for the credit), and a link to the licences of the
software it uses. Its links open in a new tab, since an installed app has no Back button to return
from them; two of them go to `licenses.html`, the page the build writes (below).

### Saved games

A hot-seat game or a game against the computer is saved in `localStorage`
(`chain-reaction.game`, by `keepGameText` and `keptGameText` in kept-setup.ts) after every move,
so that a reload, pull-to-refresh, the back gesture or a killed app loses nothing
([saved-game.ts](../web/src/lib/saved-game.ts); the owner's decisions are in
[mobile-pwa.md](design/mobile-pwa.md#phone-essentials-decided-2026-12-25), the format in
[online-resume.md](design/online-resume.md#as-built-local-games)). `chain-reaction.online-game` is
reserved for the online game of `online-mobile`.

- **What is saved.** `localOf(mode)` is the local game a mode shows: a local mode itself, or the
  one a review was opened from (the match keeps that game); none otherwise. `gameOf(mode)` is its
  id. App.svelte's saver effect computes `savedOf(mode, match.setup, match.history)`, a `SavedGame
  { mode, setup, moves, left }` of that game, and passes it with `match.movers` to main.ts's
  `keepGame(shown, movers)`, which records the id of the game shown in the tab's session (below)
  and applies `keeping`, a pure function of storage's save (read only if needed), this page's own
  `Save` (a game and its `savedAt`), the game shown, its movers and the time, which gives the
  page's next copy and what to write. The game shown is saved if a player here made one of its
  moves (`movedHere`: any move of a hot-seat game; against the computer, one of yours), or if it is
  the game saved (in the page or in storage): so a move and an undo, back to no move, are saved, and
  so is a review. A new game (New game or Again) replaces nothing until a player here moves in it,
  not even when the computer moves first, so that a mistaken New game or Again loses nothing: once
  the page shows another game, or none, the game of its last save is marked `left`, from the newer
  copy of it, the page's or storage's (whose moves another tab may have saved since), keeping the
  time it was saved, so that a later save by another tab stays the latest; storage is marked only
  if it still holds that game. Hosts and guests never write the save. The history is set before the
  animation, so a kill during one loses nothing.
- **The text** is JSON with its keys in a fixed order, the setup as `setupText` writes it, and a
  version, `SAVED_VERSION` [`saved-game-format` tag](../web/src/lib/saved-game.ts). `restoreGame`
  is total and strict: it checks each field's type (moves and the seed 32-bit words, `you` below
  the players, the display `game` or `analysis`, the id 16 hex digits), then that `savedText` of
  what it read is exactly the text (no field defaulted, clamped or added), then that it is not
  older than 7 days (`SAVED_TTL_MS`; expired is silent), then that the engine replays the moves
  (`replay`; none is a game whose moves were all undone). It gives `none`, `expired`, `broken` or
  `saved { game, savedAt, over }`. No version of the rules is recorded: a save would replay under
  changed rules (the owner's choice).
- **This page's copy.** main.ts keeps its last save in the page too; `lastGame()` is the newer
  (`latest`) of storage's save and that copy, so Home, then Resume works where storage is blocked,
  and of two tabs the last to save wins.
- **Straight back in.** Each tab records in `sessionStorage` (`chain-reaction.shown`, by
  `keepShownText` and `keptShownText`) the local game it shows, or `none` (`shownText`,
  `parseShown`); a reload keeps the record, a new tab or a killed app has none. On a page opened
  without a join link, main.ts opens the saved game at once with `play.reopen`, before mounting App,
  if it is unfinished and (`reopened`) the tab's record names it, or, without a record, it is not
  marked `left`. So a tab that was on the start screen, having gone Home or never having shown the
  game (a guest's page, or a tab opened beside another), reloads onto the start screen: the update
  button, which reloads only from there, does not throw the player into a game. Since another tab
  that leaves the same game marks it `left`, a page that shows the saved game confirms it as it
  goes away (`visibilitychange` to hidden, and `pagehide`): `markedShown` gives storage's save
  marked not left, its moves and time kept, which main.ts writes, so that a killed app still goes
  back in. App's `followed` starts at `match.last`, so that the analysis panel does not follow the
  last move again. A join link goes straight to joining, as before, and leaves the save alone.
- **The offer.** App reads `lastGame()` whenever the start screen shows, and on the `storage`
  event (another tab saved). Start.svelte offers `offerOf` of it, first among the choices: "Resume
  game" for an unfinished game, "Last game" for a finished one, with its mode's icon (`here`,
  `computer` or `tree`). App's `resume` reads the save afresh, cancels a preview, forgets the setup
  edited on the start screen, calls `play.reopen` and resets the panel's moves to follow (as
  `undo` does); a finished game then opens in its review (`analyse`, as the game-over banner's
  Analyse), whose Back leads to its game-over screen.
- **Notices** (`SaveNotice`, `saveNoticeText`, shown by [Notices](../web/src/lib/Notices.svelte)
  in a live region that is in the page, empty, before its lines, each dismissible): a save that cannot be restored ("The saved game could not be restored.", not
  an expired one) on the start screen; storage that refuses a save ("The game could not be saved
  in this browser."), once per page; and "This game is open in another tab." on the game screen.
- **Two tabs.** The tabs share a `BroadcastChannel` (`chain-reaction.presence`, created in main.ts
  if the browser has one; without it, nothing is told), each with an id drawn by `drawGameId`.
  [presence.svelte.ts](../web/src/lib/presence.svelte.ts) is a pure `step` of a tab over `shown`
  (the local game shown, from `gameOf`, sent by an App effect), `opened` (straight back in, or
  Resume), `heard` and `dismissed`: a tab that opens a game asks `asking` with its id, every tab
  that shows that game answers `playing` to that id, and only the tab that asked shows the notice,
  until it is dismissed or the tab shows another game (a dismiss ends the question, so an answer
  still on its way tells it nothing); an answer to another tab tells it nothing. Messages are parsed (`parsePresenceMessage`), since another page of the same
  site may use the same name. The game still opens; the last tab to save wins.

## Boards and end rules

| Concept            | Defined                                                                                       | Checked                                         |
| ------------------ | --------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| square, hex grids  | `Grid`, `HexGrid` in [graph.rs](../crates/engine/src/graph.rs)                                 | `graph_laws` and geometry properties            |
| holes              | `Induced` in graph.rs; `Board::Holes` in [grid.rs](../crates/protocol/src/grid.rs)             | `Rules::new` (order, range, connected, ≥ 2 cells) |
| random boards      | [random.rs](../crates/protocol/src/random.rs); the seed drawn in Start.svelte                  | `random_boards_keep_their_promises` and the deterministic tests of boards.rs |
| limits             | `LIMITS` in grid.rs                                                                            | `Rules::new`                                    |
| end rules          | `EndRule` in [game.rs](../crates/engine/src/game.rs); `grid::EndRule` on the wire              | `Setup::new`; the UI offers only available ones |
| board on the page  | `layout.ts`, `BoardView.svelte`                                                               | `layout.test.ts` against the real engine        |

A random board is a square grid with holes, symmetric under the half-turn about the centre, and
_fair_: connected, every cell with at least 2 neighbours (`MIN_DEGREE`). Between 15 % (rounded up,
on grids with both sides at least 3, `DENSE_FROM`) and 30 % (rounded down) of the cells are holes
(`REMOVED_PERCENT`, `hole_bounds`). Narrower grids may hold fewer, or none: 2 × 2, 2 × 3 and 2 × 4
hold none. It is a pure function of (rows, cols, seed), computed by a seeded `ChaCha8Rng` (the
project's one seeded generator, shared with the algorithm): it draws a
target number of holes from least to most, then makes up to 8 (`ATTEMPTS`) greedy carvings of
shuffled `orbits`, each stopping at the target, and falls back on a depth-first `search`. Messages
carry the holes, not the seed. Decisions and reasons are in [boards.md](design/boards.md) and
[end-rules.md](design/end-rules.md).

## Build and gates

- [scripts/build-wasm](../scripts/build-wasm) builds `chain-reaction-wasm` and then
  `chain-reaction-wasm-net`, each in a cargo run of its own (so that the engine's module gets none
  of the features the network's dependencies turn on in the crates they share), with
  `--release --locked` for `wasm32-unknown-unknown` (the release profile of Cargo.toml: `opt-level
  = 3`, `lto = true`; `CARGO_TARGET_DIR` is honoured), and runs `wasm-bindgen --target web
  --remove-name-section` on each (dropping the debuggers' names of functions, about a quarter of
  the release build) into `web/src/lib/wasm` (or a given directory), which then holds
  `chain_reaction_wasm.js`, `chain_reaction_wasm.d.ts` and `chain_reaction_wasm_bg.wasm`, and the
  same three files of `chain_reaction_wasm_net`, each `.wasm` with a JSON file of its size in
  bytes beside it (`chain_reaction_wasm_net_bg.wasm.json`, read by the page's progress bar)
  [`build-wasm` tag](../scripts/build-wasm). It needs
  the dev shell: the C compilers for ring and blake3, and a wasm-bindgen-cli of the pinned version.
- The output is generated and never committed [`wasm-output` tag](../scripts/build-wasm): git,
  Prettier and ESLint ignore it, and a check fails if it, `web/dist`, `target` or `theory/.lake` is
  in the source.
- Tags tie the build together, and the `tagref` check keeps each reference pointing at its tag:
  `wasm-bindgen-version` (the wasm-bindgen crate, `=0.2.130` in [Cargo.toml](../Cargo.toml), and
  `wasm-bindgen-cli` in [flake.nix](../flake.nix) must be the same version); `getrandom-wasm`
  (browser randomness for iroh's keys needs the cfg in [.cargo/config.toml](../.cargo/config.toml)
  and the `getrandom` feature `wasm_js`, which [crates/wasm-net/Cargo.toml](../crates/wasm-net/Cargo.toml)
  declares only for `cfg(all(target_family = "wasm", target_os = "unknown"))`); `ring-wasm-cc`
  (the flake's `wasmCc`, the unwrapped clang and llvm-ar that compile the C code of ring and blake3
  for wasm, behind iroh's `tls-ring` feature); `wasm-output` (build-wasm, .gitignore,
  web/.prettierignore, web/eslint.config.js, the flake's web derivation and the
  `no-generated-files` check).

The web UI's scripts ([web/package.json](../web/package.json)), run from `web/`: `wasm` (runs
`../scripts/build-wasm src/lib/wasm`; `predev` runs it, so `npm run dev` builds the engine first),
`dev`, `build`, `preview`, `check` (`svelte-check --fail-on-warnings`), `lint`
(`eslint --max-warnings 0`), `format` and `format:check` (Prettier), and `test` (`vitest run`).
`npm run build`, `npm run check` and `npm test` do not build the engine. They use whatever is in
`web/src/lib/wasm`, and `check` and `test` fail outright on a fresh checkout (layout.test.ts,
previewer.test.ts, undo.test.ts, replay.test.ts and qr.test.ts import the modules) until `npm run wasm` or `npm run dev` has run.

**The flake.** [flake.nix](../flake.nix) is defined for `aarch64-darwin` and `x86_64-linux`.

- Packages: `engine-wasm` (runs build-wasm: both modules), `wasm-licenses` (the licences of their
  crates, below), `web` (the default: copies `engine-wasm` into
  `src/lib/wasm` and the manifest's icons (`web-icons`, below) into `public/icons`, runs `vite build`,
  then writes the credits (below); its asset URLs are relative, `base: "./"` in
  vite.config.ts, so the site can be served from any path, such as a GitHub Pages project site),
  `devlog-index`, and `lean-packages`, a fixed-output
  derivation of Mathlib and its dependencies, whose `outputHash` must be updated when
  `theory/lake-manifest.json` or the toolchain changes. Apps: `default` (`nix run` serves the web
  build on 127.0.0.1:8080 at `/chain-reaction/`, the path of the deployed site, through a
  `linkFarm` whose one entry is the build, with `Cache-Control: no-store`: every file of the Nix
  store is dated 1970, so a plain server would answer the browser's revalidation of a later build
  with 304, and the service worker would never see it) and `devlog-index`.
- Each derivation sees a fileset-filtered source (`rustSrc` is Cargo.toml, Cargo.lock, .cargo,
  clippy.toml, crates, tools and scripts), so editing the devlog rebuilds nothing. Cargo runs
  offline against crates vendored from Cargo.lock (`importCargoLock`), and npm against
  `importNpmLock` of web/package-lock.json.
- The dev shell (`devShells.default`, loaded by direnv through [.envrc](../.envrc)'s `use flake`)
  provides nixpkgs' cargo, rustc, clippy, rustfmt and rust-analyzer (no rustup, no toolchain file),
  lld, wasm-bindgen-cli, Node.js, Lean, tagref, lychee, nixfmt and shellcheck. It sets `wasmCc` and
  `nativeCc` (`CC_<host triple>` is the stdenv compiler, because the Lean release puts first on the
  PATH a clang that finds no C headers). Its shell hook sets `git config core.hooksPath .githooks`,
  which enables the commit checklist's `commit-msg` hook.
- **CI** ([.github/workflows/ci.yml](../.github/workflows/ci.yml), GitHub Actions on
  `x86_64-linux`): on pushes to `main` and on pull requests, one job builds every check of the flake
but `theory` (Lean and Mathlib are left out of CI for now); another
  builds `web-test`, `web-lint`, `web-manifest`, `web-credits` and `web`, and on `main` a third deploys the build to GitHub Pages
  (`upload-pages-artifact`, `deploy-pages`), so the deploy waits only for the web app's checks.
  Nothing is cached but nixpkgs' public cache, cache.nixos.org. The actions are pinned to commits,
  and the `actionlint` check of the flake checks the workflow.

The algorithm's match runner is a binary of the workspace: `cargo run --release -p chain-reaction-ai
--bin arena -- --suite quick` (see [algorithm.md](algorithm.md#the-arena)). No package of the flake
builds it. `crates/ai` is built for WebAssembly as a dependency of `crates/wasm`, by build-wasm.

The computer's worker is bundled by Vite from `new Worker(new URL("./lib/computer.worker.ts",
import.meta.url), { type: "module" })` in main.ts, as an ES module (`worker.format: "es"` in
[vite.config.ts](../web/vite.config.ts)); it fetches the same `.wasm` asset as the page, the
engine's module (it imports engine.ts, never net.ts). The analysis worker
(`./lib/analysis.worker.ts`) is bundled the same way.

**Installing.** The site is an installable web app. [web/public](../web/public) holds the web app
manifest, `manifest.webmanifest`, which Vite copies unhashed to the site's root, beside
`index.html`; `start_url` and `scope` are `./` and resolve against the manifest's own URL, so the
app is the directory it is served from (`/chain-reaction/` on GitHub Pages). Its `id` is written
out, `/chain-reaction/`, because it resolves against the origin. It names the app "Chain
Reaction", opens it `standalone`, with `#161618` (the dark theme's background) as background and
theme colour, and sets no orientation. [index.html](../web/index.html) links the manifest and the
Apple touch icon by root-absolute URLs, which Vite rewrites to `./…` when the files exist in
`public/` at build time [`public-links` tag](../web/index.html): in the flake's build, which puts
the PNGs there. A local `npm run build` has no PNGs and keeps `/icons/apple-touch-icon.png`, a link
outside the app, harmless locally. The favicon is linked relatively, to the source file
`web/icons/icon.svg`, which Vite hashes into `assets/`. Two `theme-color` metas give the theme's
backgrounds, `#f7f7f5` in light and `#161618` in dark (app.css). The icons are rendered by the
flake's `web-icons` from [web/icons](../web/icons/README.md)' two SVGs (resvg, then oxipng):
`icon-192.png`, `icon-512.png`, the maskable `maskable-192.png` and `maskable-512.png`, and
`apple-touch-icon.png`, 180 pixels on `#161618` [`web-icons` tag](../flake.nix); the shared
`preBuild` of every web derivation copies them in, since `// attrs` in `webDerivation` is shallow.
The `web-manifest` check reads the built site: the manifest sits at the root, `index.html` links it
and the touch icon as `./manifest.webmanifest` and `./icons/apple-touch-icon.png`, and every icon
the manifest names exists.

**On phones.** The viewport meta of [index.html](../web/index.html) sets `viewport-fit=cover`,
so that the page reaches under the notch, the status bar and the home indicator of an installed
app; each screen's `main` (the game in App.svelte, the review, the start screen) pads itself by
the larger of its own padding and `env(safe-area-inset-*)` on each side, and the toolbar's and
the start screen's popovers sit at least 16px below the top inset [`safe-areas`
tag](../web/index.html). Where there is no inset, as in a desktop browser, the insets are 0 and
the paddings are as before. `overscroll-behavior-y: none` on the root (app.css) keeps a pull at
the top of the page from reloading it (pull-to-refresh, in Chrome on Android; Safari's support is
partial); panels that scroll inside keep their own behaviour. Every field's text is at least 16px
(the seat menu, the horizon's moves, the join link), since iOS zooms the page in, and does not
zoom out, when a field with smaller text is focused [`no-focus-zoom` tag](../web/src/app.css);
the viewport sets no `maximum-scale`, so the player can still zoom. Every control a finger taps
is at least 44 × 44 CSS px, app.css's `--tap` [`tap-size` tag](../web/src/app.css): on the start
screen the steppers and the grid tracks that hold them, the board kinds, the reroll and update
buttons, the *You play* select, the *Advanced* summary (its padding centres its one line in
`--tap`, so that it keeps its disclosure marker), the end rules, the *Preview reactions* option,
the horizon's field, Credits and the credits' link on a line of its own (the two in a sentence
stay text); the review's step buttons and its summary's moves; the game-over
actions; the Invite's link field and buttons (its one column is `minmax(0, 1fr)`, so the field
narrows to fit a 320px screen); the notices' Dismiss; the preview's Explode and Cancel; the
analysis panel's zoom buttons and its strip's Play and Focus, and its crumbs where the pointer is coarse (a finger), where the
trail stays one row that scrolls sideways, kept at its end (the focus), so that a deep focus
takes no more of the panel's height. Two kinds
of button look smaller and take the tap in an area of `--tap` around their centre, their `::after`
(the `tap-area` class of app.css): the toolbar's buttons, which look 40 px so that the bar is no
wider (at 390px it shares one row with two scores in hot-seat, and wraps under them against the
computer and in the analysis mode, whose scores or bar are wider), 4 px apart so that the areas
meet without overlapping; and the analysis panel's collapse button, so that the panel's header
keeps its height. The analysis tree's cards hide their own Play and Focus buttons (28 px) where the
pointer is coarse, the strip having the selected card's. Not yet (`phone-layouts`): the board's
cells, the analysis tree's cards, and the advantage chart.

**Offline.** A hand-written service worker makes the site work offline (design:
[mobile-pwa](design/mobile-pwa.md)). The `offline` plugin in [vite.config.ts](../web/vite.config.ts)
(builds only) emits [src/sw/sw.ts](../web/src/sw/sw.ts) as `sw.js` and
[src/sw/retire.ts](../web/src/sw/retire.ts) as `sw-retire.js`, unhashed at the site's root, so that
the worker's scope is the app's directory (GitHub Pages cannot send `Service-Worker-Allowed`).
Both are registered as classic scripts, so the build fails if either chunk imports or exports
anything, and the two share no module (one would become a chunk of its own); the page and the
worker share none either, so the cache prefix and the hit header are written in both, tied by
tags. The plugin then writes the build record (`Build` in [offline.ts](../web/src/sw/offline.ts))
in place of the string `"__BUILD__"` in sw.js, between `/*build*/` markers
[`sw-build-record` tag](../web/vite.config.ts): `page`, the SHA-256 of `index.html`; `version`, 12
hex digits of the SHA-256 of `index.html` and sw.js's code, so sw.js changes with every build that
changes a file the worker caches (every hashed file's name is in `index.html`, or in a script it
names), which is how browsers notice an update; a build that changes only `public/` (the manifest,
the icons' PNGs) leaves sw.js as it was, and browsers fetch those files anew on their own; and the files, classified by
[precache.ts](../web/src/sw/precache.ts) [`precache-rule` tag](../web/src/sw/precache.ts): an
asset that only chunks no entry reaches by static imports import is on demand (today the
network's `.wasm` alone), every other file is precached (about 795 KB: the page, its script and
stylesheet, both workers' scripts, the engine's `.wasm`, the favicon and the network's chunk of
bindings). The build fails if the precache exceeds 1.5 MB. Not cached: the manifest, the icons'
PNGs and sw.js.

- **Caches.** Every name starts with `chain-reaction/` [`cache-prefix` tag](../web/src/sw/offline.ts),
  and the worker never reads or deletes a cache without it, since the origin is shared:
  `chain-reaction/shell-<version>` (one build's precache) and `chain-reaction/net` (files stored on
  first use, by URL).
- **Install** fetches the precache (the page with `cache: "no-cache"`, the hashed files by
  default, a failure retried once with `cache: "reload"`), refuses a page whose SHA-256 is not
  `page` (a stale copy would name files the build lacks; a server that rewrites the page would
  refuse every install, silently), and stores everything only once all has arrived; on any failure
  it deletes its cache and rejects. No `skipWaiting`.
- **Activate** deletes every other `chain-reaction/shell-*` and every file in `chain-reaction/net`
  not of its own build: only the current build is kept. No `clients.claim()`, so a page loaded
  without a worker stays without one, and works offline from its next load.
- **Fetch.** A request that is not a GET, or not under the scope, is left to the network (online
  play's relays never reach the worker). A navigation to the scope or its `index.html`, with any
  query, gets the stored page; another navigation is left alone. Any other request is answered
  from the build's shell, then from `chain-reaction/net`, else fetched; a file on demand that
  arrives whole is stored, marked with the hit header, while the page reads it (`event.waitUntil`
  keeps the worker alive), and a body cut off part-way stores nothing. Anything that fails falls
  back to the network.
- **Message.** `{ kind: "skipWaiting" }` from the page [`sw-message` tag](../web/src/sw/offline.ts)
  makes a waiting worker take over.
- **The kill switch.** `nix build .#web-retired` is the site with sw-retire.js copied over sw.js.
  Deployed in place of the site, it takes over at once (`skipWaiting`, `clients.claim()`), deletes
  every `chain-reaction/` cache and answers nothing, so pages are served from the network. Removing
  sw.js from the site would not do: browsers keep an installed worker whose script has gone.

**Credits.** The site carries the licences of everything it ships
[`licenses-page` tag](../scripts/licenses-page), as Markdown, `licenses.md`, and that Markdown
rendered, `licenses.html`, both at the root, neither precached. The `web` package writes them after
`vite build` with [scripts/licenses-page](../scripts/licenses-page), then deletes Vite's report;
a local `npm run build` has no credits, so the start screen's links to them go nowhere locally.

- **Sources.** The game's own licence: [LICENSE](../LICENSE) (MIT, with its exceptions: the
  icon, CC BY 3.0, and the old game's font, GPL). The icon's credit, written in the script. The npm
  packages Vite bundled, from its report, `.vite/licenses.json` (`build.license` in vite.config.ts;
  the `offline` plugin leaves it out of the build record). The crates of each WebAssembly module,
  from the flake's `wasm-licenses` [`wasm-licenses` tag](../flake.nix): cargo-about (from nixpkgs),
  offline, for `wasm32-unknown-unknown`, without build or dev dependencies, against
  [tools/licenses/about.toml](../tools/licenses/about.toml), whose list of accepted licences fails
  the build on any other [`accepted-licenses` tag](../tools/licenses/about.toml); one JSON file per
  module, each licence text with the crates under it, this project's own left out. A shipped crate
  with a NOTICE file (which Apache-2.0 asks to be passed on, and cargo-about does not collect) fails
  the build; today only `cfg_aliases` has one, a build dependency. Proc-macro crates are listed
  though not compiled into the modules.
- **The Markdown.** Sections: Chain Reaction (the LICENSE file), the icon, the npm packages (one
  heading each, with its licence), and each module's crates (one heading per licence text, listing
  the crates under it). Every licence text is a fenced code block (a fence the script checks no
  text holds), so it is shown as written.
- **The page.** cmark-gfm renders the Markdown in its safe mode, so no text from a package can put
  HTML in the page, inside [web/licenses/page.html](../web/licenses/page.html): a static page with
  the theme's colours (light and dark) in its own stylesheet, a link back to the game, and no
  script.
- **The check.** `web-credits` reads the built site: both files at the root; the Markdown names the
  game's licence, the icon's credit, Svelte, iroh, wasm-bindgen and both modules; the page was
  rendered and has no script; the page's script links `licenses.html`; sw.js does not precache the
  credits; Vite's report is not deployed.

`npm run check` type-checks the worker against the worker's globals with its own
[tsconfig](../web/src/sw/tsconfig.json) (`tsc -p src/sw/tsconfig.json`); the page's tsconfig
excludes `src/sw`. The `web-manifest` check also reads the workers: both sit at the root and
parse as classic scripts (`vm.Script` in Node, which refuses `import`, `export` and
`import.meta`), and every file in sw.js's build record exists in the build.

`nix flake check` is the single gate. Its checks: `web` (the build), `rust-tests`
(`cargo test --workspace`, the algorithm's tests included), `clippy`, `rustfmt`, `web-lint` (exactly
`npm run check && npm run lint && npm run format:check`), `web-test` (`npm test`), `theory`
(`lake build --wfail`), `tagref`, `markdown-links` (lychee, offline, anchors included),
`devlog-index`, `nixfmt`, `shellcheck`, `commit-checklist`, `no-generated-files` (the engine's
bindings, `web/public/icons`, `web/dist`, `target` and `theory/.lake` are never committed),
`web-manifest` (below), `web-credits` (below) and `wasm-budget`, which fails if the engine's module (`chain_reaction_wasm_bg.wasm` of `engine-wasm`)
is larger than its budget, 640,000 bytes (it measured 508,030 when the budget was set), so that
the split cannot quietly erode. The generated
TypeScript types are never stale in a check, because `web-lint` and `web-test` type-check and test
the UI against a fresh `engine-wasm`.

## Testing

Each layer is tested through its public interface, with property tests first.

- **Engine** ([tests/properties](../crates/engine/tests/properties/main.rs), proptest).
  - [graph.rs](../crates/engine/tests/properties/graph.rs) checks the graph laws in plain
    `proptest!` blocks (`grids_are_graphs`, `hex_grids_are_graphs`, `induced_grids_are_graphs`,
    `induced_hex_grids_are_graphs`, `adjacency_graphs_are_graphs`, …), geometry
    (`hex_cells_are_adjacent_exactly_at_unit_distance`, `interior_hex_cells_have_six_neighbours`,
    degree sums), `Induced::new` and `without`, and `ConnectedGraph::new`. Its regressions are
    committed in [proptest-regressions/graph.txt](../crates/engine/tests/proptest-regressions/graph.txt).
  - [rules.rs](../crates/engine/tests/properties/rules.rs) and
    [end_rules.rs](../crates/engine/tests/properties/end_rules.rs) use the macro
    `on_random_games!` of [support.rs](../crates/engine/tests/properties/support.rs), which runs a
    property on random square, hexagonal and holed grids up to 6 × 6, connected graphs up to 12
    vertices and "crowded" graphs up to 4 vertices; its `small` variant uses grids up to 4 × 4 and
    graphs up to 7 vertices. Games have 2 to 4 players. rules.rs checks, under every end rule:
    waves against a literal reference implementation of firing in random order (chips conserved,
    only the mover's vertices fire, captures exactly the owner changes); the same board and
    odometer as random sequential orders; the endless test against brute-force cycle detection
    (`small`); the turn bound; legal moves and skips; the outcome of every end against the final
    board (`the_outcome_agrees_with_the_final_board`); replay; and the reaction after an endless
    move against the reference (`the_reaction_continues_the_waves`: it starts on the last reported
    board, it gives `3n` waves without ending, every wave fires the unstable vertices, at least
    one, chips are conserved and every vertex holding chips is the mover's). Its
    `most_chips_games_end_within_the_turn_bound` runs under Most chips only. Each property of
    end_rules.rs runs under its own rule (Elimination, Misère against Most chips for two, One owner,
    Fixed horizon), and end_rules.rs also checks which setups each rule allows and two fixed games
    (`a_player_who_has_not_moved_is_skipped_not_out`,
    `an_endless_last_move_under_a_fixed_horizon_wins_for_its_mover`).
- **Protocol** ([tests/properties](../crates/protocol/tests/properties/main.rs)). `boards.rs` checks
  `Rules::new` and random boards against an independent oracle on (row, column) positions, and has
  deterministic tests: the fallback search reaches the density on every size, small grids hold no
  holes, and different seeds give different boards. `codec.rs` checks round trips, totality and the
  fixed `Hello`; `convergence.rs` simulates a host and guests under random connects, reloads,
  disconnects and moves, and checks that honest peers agree; `tampering.rs` rejects rewritten,
  shortened, illegal or foreign histories and bad seats. `turns.rs` checks that a move is played
  exactly when it is allowed (for guests' moves and moves here alike), that a rejected move changes
  nothing and the sender gets the first reason with the move as sent, and that joins and leaves
  change only their peer's seat: a join seats the peer in its own seat or the first open one, or
  refuses it; a leave opens the seat before the start and only marks the peer disconnected after
  it; once started, every seat keeps its holder.
- **Algorithm** ([tests/properties](../crates/ai/tests/properties/main.rs), proptest): the law of
  agents for every agent under every end rule on grids, hexagonal grids and grids with holes;
  alpha-beta against a plain minimax, iterative deepening and its budgets, the study of a position
  against a plain minimax over steps, and the arena's accounting, also under every end rule. [algorithm.md](algorithm.md#tests) lists them.
- **Net** ([tests/sessions](../crates/net/tests/sessions/main.rs), tokio): real iroh endpoints on
  127.0.0.1 with relays disabled. A game to its end, a full game, reloads, replaced connections,
  retries, version mismatches, malformed, oversized, truncated and silent peers, backlog, and every
  way a session ends. These use Classic boards only.
- **Bindings** (`mod tests` in [lib.rs](../crates/wasm/src/lib.rs),
  [computer.rs](../crates/wasm/src/computer.rs) and [analysis.rs](../crates/wasm/src/analysis.rs)
  of the engine's module, and in [lib.rs](../crates/wasm-net/src/lib.rs) and
  [qr.rs](../crates/wasm-net/src/qr.rs) of the network's, run natively; the lobby's test compares
  the network's answer with the engine module's `Game`, so that the two agree on setups): the rules re-derived from the interface data alone, without the engine, over random
  games of every board and rule, so that a wrong conversion shows (the reaction included:
  `check_reaction`, which also checks that it gives `3n` waves without ending); a preview returns
  what playing the same vertex returns in the game replayed from its setup and moves, and changes
  nothing, at every turn and once the game is over (`a_preview_is_the_move_it_previews`); setups
  accepted exactly when the protocol accepts them; keys, tickets and lobbies. For the computer, on
  random games of every board and rule, with a clock that ticks a millisecond per reading: its move
  is legal and a function of the request; a finished game has no move; an illegal history is
  reported at its first illegal move with the engine's reason (in the protocol's order); a setup is
  answered exactly when it is accepted. `BrowserClock` itself is not tested natively, where it
  cannot run. For the analysis, on random games of every board and rule, on the ticking clock: each step
  ranks every legal move once, in exact runs, one step deeper than the last; a move that ends the
  game is scored as won or lost for the viewer in one ply (with no winner, an estimate of 0);
  every position named (each move and each position along its line) is reported once over the
  whole study, with the board, what follows and the effect the engine's preview gives; the same
  request gets the same answers; a node expanded within the horizon has the score of its best move
  and its line goes on with that move; a path off the board is refused; a finished game, a viewer
  who is not a player and a rejected setup are reported at every call; a step out of time changes
  nothing; an expansion keeps to its time, all the depths it tries sharing one deadline.
- **Web** (Vitest and fast-check). [play.test.ts](../web/src/lib/play.test.ts) tests the modes
  against a `controlledNetwork` whose answers arrive in an order fast-check generates, and the seats
  and seeds of games against the computer, that leaving such a game stops the computer, that a
  new game starts without the last one's fault, that `rewind` cancels the computer's move and
  rebuilds the game in the same mode, only against the computer, that a review leaves an
  online game (its session closed), stops the computer and goes back to a local game as it was,
  that each new local game has an id never seen, which taking moves back, a review and its return
  keep, that `reopen` enters the saved mode (id, seed, seat, display) with the saved moves and the
  computer plays with the saved seed, and that a setup the engine rejects leaves a local mode for
  the start screen;
  [match.test.ts](../web/src/lib/match.test.ts) tests the match against a scripted fake game,
including the setup and history each request carries, and the reaction of an endless move against
a fake cursor on Vitest's fake timers (its pace, skip, replay with a fresh cursor, a new game,
pausing while hidden, reduced motion from the start or asked for during it, and no timer left
running);
[computer.test.ts](../web/src/lib/computer.test.ts) tests the computer against fake workers: the
request sent and its seed, answers matched to requests in any order, the minimum time, abandoning,
every failure shown as a fault (an illegal answer and a worker that cannot be started or sent a
request included), a failed worker never asked again, `cancel` stopping a worker only while it
thinks and forgetting the fault; over random sequences of games, failures
and moments of leaving, a fault never outlives its game and every move settles with a legal vertex
or the game's abandonment; `workerConnect` against a fake `Worker`; `moveSeed` is injective in
each argument;
  [online.test.ts](../web/src/lib/online.test.ts) pushes events from a fake session, in a fixed
  order, over random games, seats and refusals.
  [offline.test.ts](../web/src/sw/offline.test.ts) drives the service worker's logic against
  caches in memory and a fake server: install stores exactly the precache, revalidates the page,
  retries a missing file once and keeps nothing if the page is not the build's or a file stays
  missing; activate, over random cache names, keeps its own shell and every cache without the
  prefix and deletes the other shells, and keeps only its own build's files stored on first use;
  over random requests, it answers exactly the GETs under its scope that are not navigations
  elsewhere; the page and the precache are served offline; the network's module is stored once
  fetched, streamed to the page meanwhile, and served again marked; a failed answer, a full cache
  or a body cut off stores nothing and still answers; failing caches fall back to the network.
  [update.test.ts](../web/src/lib/update.test.ts) checks `step` against the table, cell by cell;
  over random sequences of events, a reload comes only after a press, at most once, and only on
  `apply` or a safe `controllerChanged`; and the updater against fake effects (the waiting worker
  asked and given its time, offered again when it does not take over, no reload of a game started
  meanwhile, nothing offered on a first visit). play.test.ts checks `reloadSafe` in every mode its
  random sequences reach.
  [precache.test.ts](../web/src/sw/precache.test.ts) classifies random bundles: the two lists
  split every file but the workers, and an asset is on demand exactly when only chunks no entry
  reaches import it. [download.test.ts](../web/src/lib/download.test.ts) also checks that
  `followUnlessCached` leaves a marked response unfollowed. The helpers for streamed responses are
  in [streams.test-support.ts](../web/src/lib/streams.test-support.ts).
  [network.test.ts](../web/src/lib/network.test.ts) checks `loadOnce` over random sequences of
  failed loads (each failure forgotten, the first value kept, a load in progress shared), and that
  a network whose module cannot be loaded opens and joins nothing, reports `notLoaded`, whose words
  ask for a reload, and tries again each time.
  [analysis-tree.test.ts](../web/src/lib/analysis-tree.test.ts) runs random commands and answers
  through the tree against a made-up ranking: what it asks for is exactly the expanded, open nodes
  drawn that are not known, each once per step; an answer about another position is ignored; each
  node along a move's line gets the line's next move, which stays shown while the node is asked
  for once expanded and which a ranking replaces, the lines of a nearer ranking winning; a node
  ranked at a shallower step is asked again once the study goes deeper, but once per step even
  when its answer is shallower, so that the nodes after it are asked too; a node no longer
  expanded drops a shallower ranking at the next step, and the origin's line shows through it;
  re-rooting keeps what is known below the node played, its decided scores counted from the new
  origin, the runs opened and the focus; revisiting keeps all a tree knew, marked earlier, with
  what was opened, the focus back on the origin; and the moves suggested on the board are whole runs, the
  best first, ranked without gaps, at most 5, or the whole best run unranked when it alone is
  longer, and nothing when every move is as good.
  [tree-outline.test.ts](../web/src/lib/tree-outline.test.ts) checks the outline (each item once,
  after its parent, one level below), the trail, that the keys follow the WAI-ARIA tree pattern,
  and that the keyboard focus (`refocus`), through random commands and the answers that follow,
  stays exactly where it is still shown and otherwise goes to a place shown, never dropped; P
  plays a move of the position, or the first move of a run of them.
  [tree-layout.test.ts](../web/src/lib/tree-layout.test.ts) checks that no two cards overlap, that
  each node is level with its first move one column to its right (so a line is straight), a branch
  to every move, thinner branches for worse moves, and the view: zooming keeps its point fixed
  within the limits, `revealing` moves least and then shows the card, `kept` never loses the
  drawing, and `inView` agrees with the geometry.
  [mini-board.test.ts](../web/src/lib/mini-board.test.ts) checks that a mini board draws every
  cell, tints each owned cell in its owner's colour, rings the cell played and draws each chip
  once; [outcome-bar.test.ts](../web/src/lib/outcome-bar.test.ts) that the bar leans your way as
  the estimate grows, symmetrically, never all the way but for a decided outcome, and that the
  range of the replies contains the move's own lean.
  [analyst.test.ts](../web/src/lib/analyst.test.ts) drives the
  analyst against fake workers (the study asked with its budget, each step merged, one expansion
  at a time, asked again after a deeper step, a stale answer ignored, a failure shown and a new
  worker for the next position, `freeze` stopping the study and learning nothing more about the
  position left, `played` re-rooting the tree at the node a move leads to and a position of
  another game starting afresh, moves taken back showing the tree the earlier position had until
  its new study replaces it, `stop`);
  [undo.test.ts](../web/src/lib/undo.test.ts) plays random games on the real engine: an undo
  leaves the moves before your last one, after which you are to move, never the computer, and
  the same moves again give the same game, through the engine and through the match rebuilt with
  `newGame`; repeated, it stops at each of your turns back to your first, and no further; and
  Ctrl+Z or Cmd+Z, without Shift or Alt, asks for it;
  [review.test.ts](../web/src/lib/review.test.ts) checks the review's pure part over made-up
  scores and rankings: the preference of scores is a total order (a loss, estimates, a win; a
  later loss and a sooner win better); a move is rated best exactly when it scores as well as the
  best, and otherwise says what it gave away, consistently with both scores; a move is judged by
  its run against the first run, a move not ranked not at all; the position selected is rated
  first if it is not yet, and every position is rated once whatever is selected meanwhile;
  stepping stays within the game, next and previous undo each other, and the keys step only
  without a modifier; a click lands on the column under it; the chart has a column per position
  and one for the end, leaning towards the player it is drawn in, mirrored when drawn for the
  other of two players; the summary counts each player's moves and lists their worst, worst
  first; and the words of the ratings. [rater.test.ts](../web/src/lib/rater.test.ts) drives the
  rater against fake workers (a study per position for its mover, a rating at each step settled
  when the study stops, the position selected next, stale answers ignored, every move rated once
  whatever is selected, a failure shown until the next review, `stop`).
  [replay.test.ts](../web/src/lib/replay.test.ts) plays random games on the real engine: `replay`
  gives the board before each move and at the end, and refuses a move not allowed; and a real study
  of every position, for its mover, ranks the move played, its best move rated best.
  [saved-game.test.ts](../web/src/lib/saved-game.test.ts) plays random games on the real engine,
  of every setup the start screen offers (holes, hexagons and fixed horizons included): a save
  reads back as the game it saves while it is not expired, and expires after its time; whatever the
  text (any string, any JSON, a save with a field changed, added or removed), the parse never
  throws, and what it takes is exactly a save (`savedText` gives the text back) whose moves the
  engine replays; a list of changes the format does not allow, whitespace and indentation are
  rejected; every setup the engine accepts reads back as the engine reports it, no field falling
  back to a default (otherwise its games would never be offered); a match restored with `newGame`
  from a game's moves is the match that played them (view, history, movers, phase, last move and
  the request to the player to move); every change the format does not allow is rejected, on every
  save tried (one past the last seat, seed and cell first); `savedOf` is of a local game only. Two
  tabs sharing one storage, which may refuse writes for a while, do what App and main.ts do over
  random sequences of new games (hot-seat, or against the computer in either seat), moves (the
  computer's included), undos, Home, Resume and hiding: a game shown is saved exactly if a player
  here has made a move in it (an undo back to none included), so not at the computer's first move,
  and a mark keeps the time of the save it marks; each page's copy is a save made, no older than its own last, marked left exactly
  while the page shows no game of its id; with storage taking every write, every tab's last game is
  the last save made in any tab, and otherwise never older than the tab's own last save; a reload
  goes back into the game the tab showed, if storage holds it, and no other; and a killed app goes
  back into the game a tab showed as it was hidden. `reopened` takes only an unfinished game, as
  the tab's record says, or, without one, if it was not left; the record reads back; `markedShown`
  confirms only the save of the game shown; `latest` takes the newer save.
  [presence.test.ts](../web/src/lib/presence.test.ts) runs random actions of three tabs over a
  channel that delivers in any order: a tab is told that its game is played elsewhere only if it
  asked (it opened the game, and has neither dismissed the notice nor shown another) and another
  tab has shown it; with messages delivered at once, a tab that opens a game is told exactly when
  another tab shows it, until it dismisses the notice, and the tabs that answer are told nothing;
  and only well-formed messages are read from the channel.
  [analysis-server.test.ts](../web/src/lib/analysis-server.test.ts) drives the worker's logic
  against a fake engine, clock and scheduler (steps with the time left until it is spent, an exact
  step ending the study, an expansion answered between two steps, a new study or a stop ending
  one, a failure of the engine answered); and
  [analysis-text.test.ts](../web/src/lib/analysis-text.test.ts) the words of scores (in chips
  ahead or behind), of a move next to the best (in chips, with halves) and of cells' names.
  [preview.test.ts](../web/src/lib/preview.test.ts) runs random actions, new requests and turns
  elsewhere through `act` on a fake engine: a legal pick is previewed exactly when the option is on
  and its reaction spreads, and made at once otherwise; Explode makes exactly the move previewed,
  with the engine's report; Cancel makes none; another cell drops the preview and is previewed or
  played; nothing happens while no player here is to move; a preview of an earlier request is
  forgotten; while a preview is shown, Escape cancels, Enter and Space make the move unless a
  control takes them, and a held Enter or Space never does (`previewKey`).
  [cell-label.test.ts](../web/src/lib/cell-label.test.ts): a cell's name says where it is and what
  it holds, and that it is in a preview exactly when it is.
  [previewer.test.ts](../web/src/lib/previewer.test.ts) plays random actions through the previewer,
  the local seat and the match on the real engine, in hot-seat play and against a computer seat,
  with full and reduced motion: a previewed move is the engine's and leaves the game as it was, its
  first frame is the move's first step (its final board with reduced motion) and it holds on its
  final board, whose contents its cells are announced to hold (`spokenOf`); Explode plays exactly
  the report previewed; Cancel changes nothing; the seat here is never asked for the computer's
  moves. A second test stalls the clock: skipping a preview being played shows its final board at
  once and holds it, with the game unchanged, until Explode. Others test setups, layout, navigation,
  timelines, texts, links, storage, and the contrast of player colours (players.test.ts reads
  app.css, which `test.css.include` in vite.config.ts allows). The shared generators are in
  [arbitraries.test-support.ts](../web/src/lib/arbitraries.test-support.ts),
  [setup.test-support.ts](../web/src/lib/setup.test-support.ts) and
  [games.test-support.ts](../web/src/lib/games.test-support.ts) (`arbitraryGame`: random legal
  games played on the engine given, of the setups given), and the fake storages (in memory, failing
  as asked, or unreachable) in [storage.test-support.ts](../web/src/lib/storage.test-support.ts). `.svelte.ts` modules (runes,
  `$state.raw`) are tested directly, with the Svelte plugin. Only
  [layout.test.ts](../web/src/lib/layout.test.ts) (which also checks `floatOver`: inside the board's
  edges, and off the cell whenever there is room around it, beside it too), previewer.test.ts,
  undo.test.ts, replay.test.ts and saved-game.test.ts load the real WebAssembly module (and qr.test.ts the network's),
  so they need the output of `npm run wasm`. Components have no
  tests and are checked in the browser. The worker modules are not run by any test: only through
  the browser; so are sw.ts, retire.ts and the `offline` plugin, whose output the `web-manifest`
  check reads.

## Further reading

- [README](../README.md): the everyday commands.
- [Glossary](glossary.md): the terms used here.
- [The algorithm](algorithm.md), its [measured strength](algorithm-results.md), its
  [design](design/algorithm.md), and the designs of
  [play against the computer](design/play-vs-computer.md) and of
  [the analysis mode](design/analysis-mode.md).
- [Online play](design/online.md): the protocol, the state machines, connections and failures.
- [Phones and the installed app](design/mobile-pwa.md) and [the split of the WebAssembly](design/wasm-split.md).
- [Boards](design/boards.md): hexagonal boards and random boards.
- [End rules](design/end-rules.md): the five end rules and their constraints.
- [Hot-seat design studies](design/hotseat/engine.md): early studies of the engine,
  [interface](design/hotseat/interface.md) and [UI](design/hotseat/ui.md), superseded where the
  devlog records other decisions.
- [devlog/plan.md](../devlog/plan.md): what is planned and open.
