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
