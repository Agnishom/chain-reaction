# Online play: design

Peer-to-peer play over iroh, as decided with the owner on 2026-12-23. The decisions are
recorded in [the devlog](../../devlog/entries/2026-12-23-online-play.md).

## Decisions

- **The host is the hub.** Whoever creates the game shares a link. Guests connect only to the
  host. The host decides the order of the moves and relays each one to every guest. A guest must
  trust the host about who made a move, but not about whether it is legal: every peer replays the
  whole history with the engine.
- **One player per device** (revised on 2026-12-23; at first, the host could mark several seats
  "here", mixing hot-seat and online play). The host takes the first seat; each guest who joins
  takes the next open one. The game starts when no seat is open. The protocol keeps its general
  `SeatChoice` (a seat here or open); the UI always opens a game as here, then open.
- **A start screen decides the mode** (2026-12-23). The page opens on a start screen with the
  setup (grid and players, at the defaults, adjustable) and two choices: *Play here* (hot-seat)
  and *Host online*. *Against the computer* joins them once the algorithm exists. The page's URL
  carries no setup (revised on 2026-12-23): the start screen remembers the last choices in local
  storage, falling back to the defaults. A join link (`#join=…`) skips it and joins. A
  toolbar button goes back to the start screen, leaving any online game.
- **Public iroh relays** ([entry](../../devlog/entries/2026-12-23-iroh-relays.md)). In the
  browser, every connection goes through a relay. Tests run locally, without relays.

## A spike (2026-12-23)

iroh 1.7.0 builds for `wasm32-unknown-unknown` with `default-features = false,
features = ["tls-ring"]`, plus two extra settings:

- `getrandom` 0.3 with the `wasm_js` feature, and `--cfg getrandom_backend="wasm_js"` in the
  rustflags for that target.
- `ring` compiles C for `wasm32`, so `CC_wasm32_unknown_unknown` must point at an unwrapped
  clang (`llvmPackages.clang-unwrapped`), and `AR_wasm32_unknown_unknown` at `llvm-ar`.
  The `clang` on the dev shell's `PATH` is Lean's, which has no `stddef.h` for wasm.

In Chrome, two endpoints on one page exchanged a message through the public relays in about
3 s. The ticket (`iroh_tickets::endpoint::EndpointTicket`) is about 130 characters long. The
unoptimised module is about 5 MB.

## Crates

The crates follow the preamble's split: pure code, then effects at the edges.

- **`chain-reaction-protocol`** (`crates/protocol`) is pure and sans-IO, with no async code.
  - `grid` holds what the wasm crate used to do itself. It defines `Setup` (rows, columns,
    players, the `Board`: classic, with holes or hexagonal, and the `EndRule`), `LIMITS`,
    `SetupError` and `Vertex` (the cells of the board in row-major order, holes skipped), and
    `Rules`, a checked setup that holds the engine's setup and the cells. The engine's graph of
    every board is one type, `BoardGraph`, the sum of the engine's `Grid`, `Induced<Grid>` and
    `HexGrid`. The wasm crate now uses it.
  - `random` holds `random_board`, the seeded generator of grids with holes
    (`docs/design/boards.md`).
  - `record` holds `Record` (a setup and its moves) and `Replica`, a game whose every move was
    played by the engine:
    - `from_record` replays a record from the start.
    - `extend` accepts a record only if it has the same setup, begins with the replica's own
      moves, and its further moves are legal.
  - `message` holds `Hello { version }`, `ToHost` and `ToGuest`, the postcard codec and
    `MAX_FRAME`, plus `VERSION` and `ALPN`.
  - `host` and `guest` hold the state machines (below).
- **`chain-reaction-net`** (`crates/net`) is the iroh transport. It drives the state machines and
  runs both natively (tests, with tokio) and in the browser (`wasm-bindgen-futures`). It spawns
  tasks with `n0_future::task::spawn`, uses tokio's `sync` channels, and sleeps with
  `n0_future::time`.
- **`chain-reaction-wasm`** wraps the sessions for the web UI. (Since 2026-12-24 that is
  `chain-reaction-wasm-net`, a WebAssembly module of its own, loaded only to play online: see
  [wasm-split](wasm-split.md).)

## The protocol

A guest opens one bidirectional stream on ALPN `chain-reaction/game`. Each side first sends a
`Hello { version }`, whose encoding never changes. If the versions differ, the connection is
closed and both sides show the player a version mismatch. After that, messages travel as
length-prefixed frames: a 4-byte big-endian length, then a postcard body of at most `MAX_FRAME`
bytes.

- Guest → host:
  - `Join` asks for a seat: the guest's own seat if it is reconnecting, otherwise the next open one.
  - `Move { ply, vertex }` sends a move, where `ply` is the number of moves the guest has seen.
- Host → guest:
  - `State { seats, record }` holds the seats as this guest sees them (`Host`, `You`,
    `Guest { connected }`, `Open`) and the whole record. It is sent after every change.
  - `Full` says no seat is open; the connection is then closed.
  - `Rejected { ply, vertex, reason }`.

### Host state machine

The host is `Host<P>`, generic over the peer identity: `iroh::EndpointId` in the transport,
small integers in tests. It holds a `Replica` and one `HostSeat<P>` per player (`Here`, `Open`,
or `Guest { peer, connected }`). Its methods are pure. Each returns the new host and the effects
`Vec<Effect<P>>`, where an effect is `Send { to, message }` or `Close { peer }`.

- `Host::new(rules, seats: &[SeatChoice])` requires one choice per player.
- The game has **started** iff no seat is open. Before the start there are no moves, and once
  the game starts no seat opens again.
- `receive(from, Join)`:
  - A peer that already holds a seat is marked connected.
  - Otherwise the peer takes the first open seat.
  - If no seat is open, the peer gets `Send(Full)` and `Close`.
  - After any change, every connected guest is sent its `State`. A join that changes nothing
    (the peer was connected already, as when it reconnects before the host noticed it had gone)
    is answered with a `State` to the joiner only, so that one peer's joins cannot flood the
    others.
  - A join never changes another peer's seat, and once the game has started every seat keeps
    its holder.
- `receive(from, Move { ply, vertex })` rejects the move in this order:
  - `NotStarted` if the game has not started.
  - `NotYourTurn` if the seat of the player to move is not `from`'s.
  - `Stale` if `ply` is not the replica's.
  - `Illegal` if the engine rejects the move.

  Otherwise the move is played and the new state is broadcast.
- `leave(peer)`: before the start, the peer's seat opens again. After the start, it stays the
  peer's, marked disconnected, and the game waits for them. The others are told.
- `play(vertex)` is a move from a seat here. It returns `Result` and is rejected with the same
  reasons. `NotYourTurn` covers a player to move who is not here.

### Guest state machine

The guest is `Guest`. Before its first state it has no replica. Afterwards it holds a `Replica`
and the seats.

- `receive(State)`:
  - The first state is replayed with `Replica::from_record`.
  - A later state must pass `replica.extend(record)`.
  - The seats must be one per player, with exactly one `You`, and none open once a move was made.
    Once the guest's game has started, no seat may open again and the guest's seat may not move
    to another player: an honest host never does either. Before the start, the seats change
    freely (a guest who left the lobby may come back to another seat).

  If any check fails, the result is a `Problem`, which is reported to the player and not adopted:
  the guest keeps its previous state. A valid state returns the new moves for the UI to animate.
- `propose(vertex)` checks that it is the guest's turn and that the move is legal, then returns
  `ToHost::Move { ply, vertex }`. The guest does not play the move itself; it waits for the
  host's next state, which includes it. The host is the only sequencer, so no peer ever plays a
  move speculatively.

### Connections and failures

The preamble asks for explicit failure. The guest session reports a `ConnectionStatus`, one of:

- `Connecting`
- `Connected`
- `Reconnecting { attempt, cause }`, which retries with backoff: 1, 2, 4, then at most 8 seconds.
  The cause says why the last connection or attempt failed: the host could not be reached, did
  not answer in time, the connection dropped, the host broke the protocol, or the host closed the
  connection saying the guest did.
- `Ended(reason)`, where the reason is `Full`, `VersionMismatch { ours, theirs }` (the host's
  version, if its closing said it), `Left`, `HostLeft`, `Replaced` (the same key connected from
  another tab), `Refused` (the host's endpoint turned the connection down in the TLS handshake:
  it does not serve this game), or `EndpointClosed` (the guest's own endpoint is closed). These
  are the failures that retrying would not change.

On reconnecting, the guest sends `Join` again and reclaims its seat by its endpoint id. Until
the host's next `State` arrives, the UI offers no move to a seat of the guest: its own move may
have been played while it was away. The host session reports every guest's connection through
the seats, and reports a peer's protocol violations (a malformed frame, a version mismatch, a
missing hello, a backlog) as problems.

Peers are untrusted, so neither side holds on to a peer, or piles up work for it, without bound:

- A connection whose hello does not arrive within 10 seconds is closed.
- At most 32 messages wait to be written to a connection. They pile up only if the other side
  stops reading, since a side writes far less than a stream's flow-control window holds; the host
  closes a connection whose backlog goes past that.
- A side bears 8 malformed frames on a connection, each reported, and closes it at the next.
- A guest reports a state that changes nothing only as the first of a connection.

When the host closes a connection it says why in QUIC's application error code (`Left`,
`HostLeft`, `Full`, `VersionMismatch` with its hello as the reason, `Replaced`, `Violation`). The
host keeps each peer's newest connection, by the order in which connections arrived, not the
order in which their handshakes finished.

The browser keeps each tab's iroh secret key in `sessionStorage`. A guest who reloads the page
therefore comes back as the same peer and takes back their seat, and the next `State` rebuilds
their game. A host opens each game with a fresh key instead, so that each game has its own
endpoint id and link: a guest still reconnecting to a game that is gone cannot take a seat in the
host's next game. A page that goes away (`pagehide`) closes its session, so that its peers are
told at once. Resuming the host after a reload, and saving every player's game so that phones
survive the background, are designed in [online-resume.md](online-resume.md) (`online-mobile`).
The host cannot yet free a seat (a guest
who holds a lobby seat, or leaves during the game, keeps it): that is an open question for the
owner (`online-seat-control`).

## Web UI

- `GameView` gains `moves`, the number of moves made, so that a move source knows which ply it
  is waiting for.
- A move source for online play waits for the session's record to contain the move at that ply.
  A seat here first takes a pick on the board and submits it: to the host's state machine if this
  is the host, or as a `Move` to the host if this is a guest. Then it waits for the move to be
  confirmed. The match loop does not change. It plays every confirmed move on the UI's own
  engine handle, which animates it.
- Hosting: *Host online* on the start screen opens the game and shows its link, with a copy
  button, and the seats as they fill. There are no seat toggles. While the game is being opened,
  the start screen stays, and a failure to open it is shown there. Once the game is open, the
  link and the seats are shown above the board until no seat is open. After that, a toolbar
  button (*Invite*) shows them in a popover.
- Going home: the toolbar's home button (*Home*, or *Leave game* when it leaves an online game
  or a failed join) goes back to the start screen, which shows the last game's setup. The new
  game button and the game-over banner's *New game* replay the same setup in hot-seat play. Online,
  the banner's *New game* goes to the start screen instead. The setup is chosen only on the start
  screen, so the toolbar has no setup popover.
- Joining: the link is the page's URL with `#join=<ticket>`. The ticket goes in the fragment, so
  it is never sent to the web server.
- Status at a glance: the scoreboard marks each remote seat, and says whether it is connected.
  The connection status and any reported problems are shown, never ignored.

## Tests

- Protocol, as property tests:
  - Honest peers converge, under random seat choices, joins (including ones refused because the
    game is full), moves, disconnections and reconnections, and per-peer FIFO delivery. At every
    point each guest's moves are a prefix of the host's, and when no messages are left they are
    equal.
    A peer is refused only when it holds no seat and none is open; a leave before the start
    gives up the seat, after it keeps the seat, disconnected; a join changes no other peer's
    seat; and once the game has started every seat keeps its holder.
  - A tampered record is rejected and leaves the guest's state unchanged. The tampering may
    rewrite an earlier move, change the setup, append an illegal move, or shorten the history.
    So are seats that do not fit, or that open again or move the guest after the start.
  - A move from a peer whose turn it is not is never played, and a rejected move is rejected for
    the first reason in the documented order.
  - The codec round-trips every message, and decoding arbitrary bytes never panics.
- Net, natively with tokio: a host and two guests on `127.0.0.1` with `presets::Minimal` and
  `RelayMode::Disabled`, so no internet is used. They play a game to the end and agree on its
  record. A guest drops and reconnects, and a third guest is refused because the game is full.
  Raw peers break the protocol on either side (malformed, oversized and truncated frames,
  silence, a peer that stops reading, a state that does not extend the game), and the sessions'
  ends are each reached (the host leaves, the guest leaves while reconnecting or in the lobby,
  an unexplained version mismatch, an endpoint that does not serve the game, a closed endpoint).
- Browser: two tabs against the public relays, checked by hand.

## QR code for the join link (2026-12-24)

- **The owner:** a QR code of the join link, beside the copy button, so a guest in the same room
  can join without typing. (Shortening the link itself was considered and set aside for now.)
- **The lead's calls:**
  - A QR button (icon, with a tooltip) next to the copy button in the invitation; it shows the
    code of the exact link the copy button copies, and hides it again.
  - The code is computed in Rust with the `qrcode` crate (pure Rust, pinned in `Cargo.lock`) and
    returned to the page as a module matrix through the bindings; the page draws it as an SVG, so
    no new npm dependency. Error correction level M.
  - The code is always dark modules on a light background with its quiet zone, in both themes,
    since inverted codes scan badly on many phones. It has an accessible name ("QR code of the
    join link"); the link itself stays the text alternative.
- **QR shown by default (owner, 2026-12-24):** the invitation opens with the QR code showing (the
  button still hides it), and the link's field is narrow. Your own seat is marked *You* with a
  person icon, in the invitation and the scoreboard, not *Here* with a monitor, which read as a
  computer opponent.
