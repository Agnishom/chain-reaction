# Playing against the computer: design

The first vertical slice of single-player play (2026-12-23). The owner's direction is to get an
algorithm working end to end now, and tune it later.

## The lead's calls

- **The start screen** gains *Against the computer*, beside *Play here* and *Host online*. You
  are the first player and every other player is the computer. The setup's choices (board,
  players, end rule) apply as for the other modes. There is one strength for now; choosing a
  strength is a later item.
- **The algorithm** is the `Search` agent of `crates/ai` (see `docs/algorithm.md`). In the
  browser it has a time budget, about half a second a move. Its moves are shown with the same
  animation as anyone's.
- **Off the main thread.** A Web Worker loads its own instance of the WebAssembly module. For
  each move it is sent the setup, the history and a seed, and it answers with a vertex. The UI
  never blocks. Like any move source, the worker's answer goes through the engine, which rejects
  an illegal move. A worker that fails is reported; it is not ignored.
- **Reproducibility.** A game draws a seed when it starts, and the seed of each move is derived
  from the game's seed and the number of moves made. With a time budget the search may reach a
  different depth on another machine, so a game is reproducible only under a node budget, as in
  the arena. This is stated in the algorithm's documentation.
- **The match loop does not change.** A computer seat is a move source, like a seat here or a
  peer online.

## Choosing your seat (2026-12-24)

- **The owner:** the player chooses whether they go first, second, or at random.
- **The lead's calls:**
  - A *You play* choice on the start screen beside *Against the computer*: one option per seat
    (1st, 2nd, … up to the number of players, so with two players exactly First / Second) and
    *Random*. The default is First, today's behaviour. It is remembered in this browser with the
    other choices.
  - *Random* draws your seat afresh for each game, New game included, from the same source as the
    game's seed. Every other seat is the computer.
  - The scoreboard already marks which seat is yours ("at this device") and which are the
    computer's; nothing else changes. The analysis mode will reuse the choice.
- **Hosted games too (owner, 2026-12-24):** the same choice applies when hosting online. The
  lead's calls: there is one *You play* choice on the start screen, shared by *Against the
  computer* and *Host online*, so it sits where it visibly applies to both. The host takes the
  chosen seat and every other seat is open; guests take the open seats in the order they join, so
  with the host second the first guest moves first. *Random* is drawn when the game is opened
  (online, *New game* goes back to the start screen, so each hosted game draws afresh). The
  protocol already lets the host mark any seat as its own (`SeatChoice`), so it does not change;
  only `hostChoices` takes the seat.
- **Hot-seat last (owner, 2026-12-24):** *Play here* is renamed *Hot-seat* and moved to the end
  of the ways to play. The lead's calls: the *You play* select now heads the list, above the three
  choices that use it; Hot-seat is set apart below them; *Against the computer*, now first, takes
  the default focus and the primary style.
