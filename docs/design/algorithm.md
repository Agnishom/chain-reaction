# The algorithm: design

On 2026-12-23 the owner asked for an hour of autonomous work on an algorithm to play against.
The calls below are the lead's. They follow the preamble's algorithm guidelines and are open to
review. How the algorithm is built is described in `docs/algorithm.md`; this note keeps the
decisions and their reasons.

## Crate

**`chain-reaction-ai`** (`crates/ai`) is pure and deterministic, like the engine. It sees only
the game state and chooses among the legal moves the engine reports.

- **`Agent`** is a trait: given a game in progress and a seeded random number generator, return
  a legal vertex. Its law says the vertex is one of the legal moves and that the same seed gives
  the same choice. A property test checks the law for every agent.
- **Randomness** comes from a seeded generator from a mature crate, passed in explicitly, so the
  same seed gives the same game.
- **Budgets** count *nodes*, where a node is one move the search plays. A node budget is
  deterministic, so benchmarks repeat. A time budget is a separate, explicit option for the
  browser.
  - A game under a time budget replays only from its recorded moves, not from its seed.

## Agents, simplest first

1. **Random:** a uniformly random legal move.
2. **Greedy:** plays every legal move and keeps the one with the best explicit evaluation, breaking
   ties with the generator.
3. **Search:** depth-limited alpha-beta with iterative deepening under a budget.
   - With three or more players it uses the *paranoid* reduction: every other player plays
     against the mover.
   - Moves are ordered by the evaluation.
   - A finished game is a win or a loss, with sooner wins better and later losses less bad. A draw
     scores 0.

## Evaluation

Explicit, documented, and a function of the position alone:

- material: the mover's chips minus the best opponent's;
- a bonus for each critical vertex (one chip short of firing) of the mover's that no critical
  enemy vertex touches;
- a penalty for each critical vertex of the mover's that touches a critical enemy vertex.

Its weights are constants with a comment saying why. They are not tuned to the benchmarks
(Goodhart).

## Measuring strength

A match runner (`arena`) plays fixed seeds for every pair of agents and every seat order, on
3×3, 5×5 and 9×6 boards with 2 players, and with 3 players where it applies. It has a quick suite
and a full one. The results are generated into `docs/algorithm-results.md`, and the agents must
beat the baselines: Search > Greedy > Random.

## Later

- Choosing a strength in the browser; tuning the evaluation once the end-rule study says which
  rules stay.
- The algorithm in the browser is the first slice of `docs/design/play-vs-computer.md`.
