# The algorithm

_Kept current with the code: a commit that changes anything described here updates this document
in the same commit._

This document describes the algorithm that plays Chain Reaction, as built in
[crates/ai](../crates/ai/src/lib.rs) (`chain-reaction-ai`), for an engineer new to the project: the
agents, the evaluation, the search, the match runner that measures them, how fast and how strong
they are, how they are tested, and what they do not do. The decisions and their reasons are in
the design note [design/algorithm.md](design/algorithm.md); the measured results are in
[algorithm-results.md](algorithm-results.md). The terms of the game (chip, vertex, threshold,
stabilization, move, owner) are those of the [glossary](glossary.md), and those of the engine
(endless, skipped, out) are defined in [architecture.md](architecture.md#terms-of-the-engine).

## Place in the architecture

The crate depends on the engine alone, plus `rand` and `rand_chacha` for its seeded generator. It
is pure and deterministic, like the engine: no I/O, no clock of its own, no randomness that is not
passed in. The bindings in `crates/wasm` depend on it: `computerMove` plays `Search` under a time
budget, in a Web Worker of the web app, which is how one plays
[against the computer](design/play-vs-computer.md) (see [In the browser](#in-the-browser)), and
the `Study` handle studies a position step by step under a time budget, in a second worker, for
the [analysis mode](design/analysis-mode.md). The
library builds for `wasm32-unknown-unknown`; only `SystemClock`, which needs the operating system's
clock, is left out there.

An agent sees the game only through the engine's public interface: `Game::status()`,
`Game::legal_moves()`, `Game::play()`, `Game::setup()` (for the graph and the players),
`Game::out()` and `End::outcome()`. It never decides itself whether a game
is over, who won or who is out, so it plays every end rule (Elimination, Most chips, One owner, Fixed horizon,
Misère; see [end-rules.md](design/end-rules.md)) without knowing which one it is playing.

| Module                                           | Responsibility                                                              |
| ------------------------------------------------ | --------------------------------------------------------------------------- |
| [agent.rs](../crates/ai/src/agent.rs)            | `Agent` and its law; `Turn`; `SeededRng` and `seeded`                       |
| [nonempty.rs](../crates/ai/src/nonempty.rs)      | `NonEmpty`: nonempty sequences, `map`, `into_map` and `try_map`, a stable sort, runs (`grouped_by`), uniform choices |
| [evaluation.rs](../crates/ai/src/evaluation.rs)  | `Score`, `exact`, `score` (exact or estimated) and `evaluate` with its weights |
| [random.rs](../crates/ai/src/random.rs), [greedy.rs](../crates/ai/src/greedy.rs) | the baselines `Random` and `Greedy`        |
| [search.rs](../crates/ai/src/search.rs)          | `Search`: alpha-beta with iterative deepening; `Value`, `Analysis`, `alpha_beta`; the horizons and traces the search is generic over |
| [search/study.rs](../crates/ai/src/search/study.rs) | `Study`: every move of a position, and of any node below it, valued for any player to a depth in steps, with lines, ties and spreads; `alpha_beta_in_steps` |
| [budget.rs](../crates/ai/src/budget.rs)          | `Budget` (nodes or time), `Clock`, `Unclocked`, `SystemClock`               |
| [roster.rs](../crates/ai/src/roster.rs)          | every agent by name: `roster`, `by_name`, `SEARCH_NODES`                    |
| [arena.rs](../crates/ai/src/arena.rs)            | `play` (one game), `Tournament`, `Matchup`, `Tally`                         |
| [bin/arena.rs](../crates/ai/src/bin/arena.rs)    | the `arena` command: suites, end rules, threads, table, CSV and Markdown output |
| [examples/search_speed.rs](../crates/ai/examples/search_speed.rs) | the node rate and depth of the search on sampled positions |
| [examples/study_depth.rs](../crates/ai/examples/study_depth.rs) | the steps a study completes in a time budget on sampled positions |

## Agents and their law

A `Turn<'g, G>` is a game in which someone is to move, with every legal move and the game after
it. Only `Turn::of(game)` makes one; it returns `None` when the game is over, and otherwise plays
each of the engine's legal moves, in the engine's order, through `Game::play`. Its moves are a
`NonEmpty`: a game that is not over always has a legal move, because the engine passes over the
players who have none and ends the game when nobody has. So no agent handles an empty list.

```rust
pub trait Agent<G: Graph> {
    fn choose(&self, turn: &Turn<'_, G>, rng: &mut SeededRng) -> G::Vertex;
}
```

**The law** (on the trait, and checked for every agent of the roster by a property test):

- _legality:_ the vertex returned is one of the turn's moves, which are the engine's legal moves;
- _determinism:_ the vertex depends only on the turn and the state of the generator, so the same
  seed gives the same choice.

An agent keeps no state between calls and sees only the game. So a game between agents is a
function of its setup, its seats and its seed, and replays from them.

**The generator.** `SeededRng` is `rand_chacha::ChaCha8Rng`, and `seeded(seed: u64)` builds one
with `SeedableRng::seed_from_u64`. Its stream for a seed is fixed by the algorithm, not by the
platform, so a game played in the browser would replay natively. It is the one seeded generator of
the project: the protocol's random boards ([random.rs](../crates/protocol/src/random.rs)) use it
too.

**The agents**, simplest first:

- **`Random`** chooses a legal move uniformly at random.
- **`Greedy`** plays every legal move and keeps one whose resulting game has the best `score` for
  the mover, ties broken uniformly at random. A move after which the engine reports the mover as
  the winner scores best, so Greedy never misses a win in one move, under any end rule.
- **`Search`** under a node budget (below). A search under a time budget is deliberately not an
  `Agent`, since its choice depends on the machine.

Uniform choices come from `NonEmpty::choose_max_by_key`: one pass of reservoir sampling, which
keeps the `k`-th element seen with the greatest key with probability `1/k`, so each of the `n`
elements with that key is chosen with probability `1/n`. The draws, and so the choice for a seed,
depend only on the keys in order. `Random` is the case where every key is equal.

The roster ([roster.rs](../crates/ai/src/roster.rs)) names `random`, `greedy` and `search` (a
search with `SEARCH_NODES` = 10,000 nodes per move), and `by_name` also reads `search:N`, a search
with `N` nodes.

## The evaluation

[evaluation.rs](../crates/ai/src/evaluation.rs) values a game for a player `p`:

- A position is _decided_ for `p` when the game is over, or when `p` is out (`Game::out()`):
  under Elimination a player who is out never moves again and cannot win, so the game is lost for
  them though it goes on. `exact(game, p)` is the score of a decided position: `Score::Won` if
  `End::outcome()` is a win for `p`, `Score::Lost` if it is a win for someone else or `p` is out,
  and `Score::Estimate(0)` for a draw. In practice only a fixed horizon gives draws: an end where
  nobody can place (`End::NoOneCanPlace`) could too, but no game has been seen to reach it (the
  engine's property `every_rule_ends_a_game_within_the_turn_bound` asserts that none of its random
  games does, under any rule; see [architecture.md](architecture.md#games)). `score(game, p)`
  is `exact(game, p)` for a decided position, and otherwise
  `Score::Estimate(evaluate(graph, players, board, p))`. The derived order of `Score` is the
  player's preference: a loss, then estimates from worse to better, then a win.
- `evaluate` is a function of the board alone: not of whose turn it is, nor of the history, nor of
  the end rule. Call a vertex _critical_ when it holds one chip fewer than its degree (its
  threshold), so that one more chip makes it fire; an empty vertex is never critical. Then

  `evaluate = CHIP · (chips of p − chips of the opponent with the most)`
  `         + SAFE_CRITICAL · (critical vertices of p with no critical enemy neighbour)`
  `         − VULNERABLE · (critical vertices of p with a critical enemy neighbour)`

| Weight          | Value | Why                                                                                         |
| --------------- | ----: | ------------------------------------------------------------------------------------------- |
| `CHIP`          |     2 | The game is won on chips, so material is the main term; 2 lets the others be half a chip.   |
| `SAFE_CRITICAL` |     1 | Half a chip: a chip there fires it and captures its neighbours, and no enemy can defuse it by firing into it first; but it is a threat, not yet chips. |
| `VULNERABLE`    |     3 | A chip and a half: a critical enemy neighbour can fire into it and capture it, which costs at least its chips and gives the captor at least two more; whether the enemy does depends on the rest of the board. |

The weights were reasoned, not tuned to the benchmarks (the preamble's Goodhart rule), and a
property test checks that the evaluation does not depend on how the board is drawn: the same game
on the transposed grid scores the same for every player at every move. The weights were reasoned
for a game won on chips. They are the same under every end rule; see [Limits](#limits).

## The search

[search.rs](../crates/ai/src/search.rs) is depth-limited alpha-beta with iterative deepening under
a budget. Its module documentation states each definition and invariant precisely; this section
summarises them.

**Values.** Every position is valued from the point of view of the _root player_, the player to
move where the search starts, as a `Value`:

- `Lost { ply }`, `Estimate(e)` or `Won { ply }`, where `ply` is the number of moves from the root
  to a position decided for the root player (the game is over, or the root player is out), and
  `Estimate` is the evaluation (or a draw, at 0);
- ordered by the root player's preference: losses (sooner worse), then estimates, then wins
  (sooner better). So the search prefers the quickest win and, when lost, the slowest loss.
- `Lost { ply: 0 }` and `Won { ply: 0 }` (a game over before any move) are never returned by a
  search, so they serve as −∞ and +∞.

**The paranoid reduction.** With three or more players, every other player is assumed to play
against the root player: positions where the root player is to move are _max_ nodes, all others
_min_ nodes. With two players this is minimax. Who is to move is read from the engine's status at
each position, so skipped players and players who are out are followed as the engine decides (a
hand-made test checks a position where a skip makes the root player move twice in a row). A
paranoid win is a forced win against any play of the others; a paranoid loss need not be one, since
the others need not cooperate.

**Minimax at depth `d`.** The depth-`d` value of a position is its exact value if it is decided
for the root player (a decided position is never expanded: a player who is out stays out, so every
line below it is lost too), its estimate if `d = 0`, and otherwise the greatest (max node) or least (min node) depth-`(d − 1)`
value of the positions after its legal moves.

**Alpha-beta.** `alpha_beta(turn, depth, rng)` computes the depth-`d` value of the root exactly,
and chooses the first move with that value in the search order. It is fail-soft: a position
searched in the window `(α, β)` returns its value if that lies strictly inside, and otherwise a
bound on the same side. At the root, each move after the first is searched in the window
`(best so far, +∞)`, since only a strictly greater value changes the choice.

**Move ordering.** Before a position's moves are searched, each child is valued as a leaf (exactly
if it is decided for the root player, by the evaluation otherwise). A max node searches the best first, a min node
the worst first (for the root player), by a stable sort. At the root, ties are broken by a key
drawn from the generator for each move, once per choice, so that equal moves are chosen uniformly
and the choice is a function of the seed. The order of the root's moves is the same at every depth.

**Iterative deepening.** `Search::analyse` first takes the search to depth 1, which is the root's
moves in that order (the first is a best one) and plays no nodes. Then it searches to depth 2, 3,
…, each a full alpha-beta search, and stops when:

1. the budget runs out: the search in progress is discarded, and the deepest completed one is
   played;
2. the maximum depth is reached (`max_depth`, unlimited for `Search::with_nodes`);
3. the move is forced (one legal move);
4. a completed search is _final_: deeper searches would give the same value and move. It is final
   when it is
   - _exact:_ every line reached a decided position, so no position was valued at the horizon,
     and a deeper search visits the same positions with the same values; or
   - _decisive:_ its value is `Won { ply: p }` or `Lost { ply: p }` with `p ≤ d`. A win means a
     strategy that wins within `p` moves against every play of the others, every line of which
     ends within the depth; a deeper search finds the same strategy and no faster one. A loss is
     symmetric: the others can win, or put the root player out, within `p` moves.

The result is an `Analysis { best, value, depth, certainty, nodes }`, where `nodes` counts every
node played, the discarded search's included.

**Budgets.** [budget.rs](../crates/ai/src/budget.rs). A _node_ is one move the search plays through
the engine. Expanding a position spends one node per legal move, all at once, before playing them
(they are all needed to order them), and only if the budget allows them all; the root's own moves,
played by `Turn::of`, are not counted.

- `Budget::Nodes(n)`: never more than `n` nodes. Deterministic: the analysis, and so the move, is a
  function of the turn, the seed and the budget. Only `Search` over a node budget (the type
  `Search<Unclocked>`) implements `Agent`.
- `Budget::Time { limit, clock }`: no expansion starts once `limit` has passed on `clock` since the
  search began, so the search may overrun by one expansion. The move depends on the machine and its
  load, so a game played under a time budget replays only from its recorded moves, not from its
  seed. A timed search is used through `Search::analyse` alone.

**Clocks.** The crate reads no clock of its own. A `Clock` gives the time elapsed since its origin,
and its law says that time never decreases. `Unclocked` is a type with no values, so a budget over
it can only count nodes. `SystemClock` is the operating system's monotonic clock, which nothing in
the workspace uses yet; it does not exist on `wasm32-unknown-unknown`, where the browser supplies
its own clock, `BrowserClock` of the bindings (below).

## Studying a position

[search/study.rs](../crates/ai/src/search/study.rs), a child module of search.rs that uses its
machinery, serves the [analysis mode](design/analysis-mode.md). `Study::new(turn, viewer, rng)`
fixes a position, the *viewer* (any player, not only the one to move) and the search order of the
root's moves (drawn from `rng`, as `Search` draws it); `study.rank(steps, budget, spreads)` and
`study.expand(path, steps, budget, spreads)` then value moves with the viewer as the root player
(the same `Value`s, plies counted from the position studied, and the paranoid reduction).

- **Steps.** A search to a fixed number of plies stops at positions where different players are
  to move, so its values flip with whose turn the horizon falls on (the first build of the analysis
  showed every move of yours at +19 and every reply at +5). A study counts its depth in *steps*: a
  step runs from a position where the viewer is to move to the next one, so it holds the viewer's
  move and every opponent's reply before the viewer's next turn, whoever is skipped or out. It also
  ends after as many plies as there are players without the viewer moving (the viewer is then
  skipped, which happens only under the rules where nobody is put out, and may stay so). Each
  position carries its horizon, the steps left and the plies into the current step, as a value of
  the `Horizon` trait that the search in search.rs is generic over (`Search` uses plies, `u32`); a
  position on the horizon is valued by the evaluation, so every estimate is read where the viewer
  is to move, except where the viewer is skipped.
- **Exact values, one tree.** `rank` searches every move of the root in the full window, so each
  has its exact value to `r` steps. `expand` values every move of any node below the root with the
  horizons that node has in the root's tree, so the whole tree is one minimax: a node's value is
  its best child's, and a move's value its best reply's. A node on the horizon (or below one) has
  no children in that tree; expanding it studies it afresh one step deep and says so
  (`Reach::Beyond`). `reach(path, steps)` says which without searching: a node within the horizon
  at some depth is within it at every greater one, and the expansions of a node beyond it are the
  same at every depth. A node decided for the viewer, or a path with an illegal move, is refused
  (`ExpandError`).
- **Lines.** Each move comes with its line, the moves expected after it down to a decided position
  or the horizon: at each position, the first child in the search order whose value is the
  position's. The search records it through the `Trace` trait (`()` for `Search`, at no cost; a
  reversed vector for the study), and it is the principal variation because every move is searched
  in the full window. The second move of a move's line is the first move of the expansion of the
  node after it.
- **Ties and order.** A `Ranking` lists every move once, in runs of equal value (`Tie`), best first
  for the player to move, the runs strictly ordered; within a run the moves keep the search order
  (at the root, by leaf value then the generator's keys; below it, by leaf value then the engine's
  order). For the player to move, its first move is the one `alpha_beta_in_steps` (alpha-beta to
  the same steps, with `Search`'s narrowing windows at the root) chooses with the same generator.
- **Spreads.** The first `spreads` moves, and the first move of each of the first `spreads` runs
  (which stands for its run in the panel), also carry their `Spread`: the least and the greatest
  value of their replies, at the same depth. The move's value is one of them (the least when
  another player replies, under the paranoid reduction); the other comes from one more search of
  the position after the move for the other side, so a spread costs about as much as the move's own
  value. A move nobody can reply to within the horizon has the spread of its value alone. Within a
  run, only the first few moves are measured: telling apart every move of a long run by its
  spread would cost a search per move, about doubling a step.
- **Budgets.** Under a node or time budget a ranking either completes, with the result it has
  under no budget, or fails with `Exhausted` (of budget.rs). A ranking is *final*
  (`is_final`) when no line reached the horizon (`Certainty::Exact`); unlike `Search`, a study does
  not stop at decisive values, since steps of uneven length do not carry the argument for plies.

Under the same steps, a ranking and an expansion are functions of the position, the viewer, the
node and the generator's state. The browser studies with the seed 0 for about a second per
position (below); [Performance](#performance) says how deep that reaches.

## In the browser

The web app plays the algorithm through `computerMove` in
[crates/wasm/src/computer.rs](../crates/wasm/src/computer.rs), called in a Web Worker that loads its
own instance of the WebAssembly module, so that the search never blocks the page
([architecture.md](architecture.md#the-life-of-a-move) follows a move through it).

- **What it is sent:** the setup, the history, a seed (`u32`) and a budget in milliseconds. It
  replays the history through the engine and refuses, as a value, a rejected setup, an illegal
  history or a game that is over; otherwise it builds the `Turn` and runs `Search::analyse` with
  `seeded(seed)`, `Budget::Time { limit: budget, clock: BrowserClock }` and no maximum depth, and
  answers with the vertex, the depth reached and the nodes played.
- **The clock:** `BrowserClock` reads `performance.now()`, which exists in pages and in workers, and
  keeps its latest reading, so that it obeys the law of `Clock` whatever the browser reports; a
  reading that is not a time counts as the end of time, which ends the search at its depth-1
  result.
- **The budget:** 500 ms a move (`BUDGET_MS` in
  [computer.svelte.ts](../web/src/lib/computer.svelte.ts)), the lead's "about half a second". As
  under any time budget, the search may overrun by one expansion; a forced move, or one whose
  search is final early, is answered sooner. The page shows no move of the computer sooner than
  300 ms after asking (`MINIMUM_MS`), so that it can be seen. There is one strength.
- **Seeds:** a game draws a seed with `crypto.getRandomValues` when it starts, and the seed of each
  move is `moveSeed(game seed, moves made)`, the finalizer of MurmurHash3 applied to the game's seed
  xor the mixed number of moves: a bijection of each argument, so every move of a game has its own
  seed and no two games share one at the same move. Under a time budget the depth reached depends
  on the machine and its load, so a game is reproducible only from its recorded moves, or under a
  node budget, as in the arena.
- **Validation:** the page accepts the vertex only if it is one of the legal moves its own engine
  reported, and plays it through that engine, like any move. An answer that is not legal is shown
  as the computer's fault (`illegal`) rather than asked again: the same request, with the same
  seed, would get the same answer.
- **The analysis:** the analysis mode holds a `Study` handle of
  [crates/wasm/src/analysis.rs](../crates/wasm/src/analysis.rs) in a worker of its own beside the
  computer's, so that a study never delays the computer's move. The handle is made from the
  setup, the history and the viewer, and goes one step deeper at each `nextDepth(budgetMs)` (the
  worker gives each step the time left of `ANALYSIS_MS` = 1000 ms, in
  [analyst.svelte.ts](../web/src/lib/analyst.svelte.ts)), or expands a node at `expand({ path },
  budgetMs)` (300 ms in all, deepening to the study's steps from the fewest at which the node is
  within the horizon, or once if it is beyond it at every depth). Its generator is seeded with the fixed
  `ANALYSIS_SEED` (0), so the scores at a given number of steps are the same on every machine and
  at every visit; only how many steps a second reaches depends on the machine. The first 5 moves
  of each ranking, and the first move of each of its first 5 runs, get their spread (`SPREADS`). Each answer names the positions it mentions with
  their boards, what follows them and what their last move did (explosions, chips captured,
  endless), only those not reported before in the same study.
- **The review of a finished game:** each move is rated by a study of the position before it, for
  the player who made it, in a worker of the review's own (the rater, in
  [rater.svelte.ts](../web/src/lib/rater.svelte.ts)), one position after another in the background,
  each for `RATING_MS` = `ANALYSIS_MS`, the same second as the analysis, so that the rating and the
  study the panel shows for the same position usually reach the same steps, where the fixed seed
  makes their scores agree. The move played is compared with the best of the same ranking (the
  first run), so both are valued by one search at one depth, from the mover's point of view
  ([review.ts](../web/src/lib/review.ts)): best when its score equals the best's; otherwise the
  chips given away, a win missed, a slower win, a loss walked into or a sooner loss. The best
  score of each position, the position's value for its mover, is the chart of the advantage. Under
  the paranoid reduction a position's value for its mover is not exactly the opposite of its value
  for the other of two players (the evaluation scores each side's critical vertices), so the
  chart, which turns each value to one player's side, reads each position as its mover's study
  saw it.

## The arena

[arena.rs](../crates/ai/src/arena.rs) plays and tallies games; [bin/arena.rs](../crates/ai/src/bin/arena.rs)
is the command.

- `play(graph, end_rule, seats, seed)` plays one game, one player per seat in seat order, every
  agent drawing from one generator seeded with `seed`, in the order of the moves. It fails with
  `PlayError::Setup` when the engine refuses the setup (Misère with more than two players, One
  owner with two, a horizon beyond the longest game), and with `PlayError::Illegal` if an agent
  breaks its law. Its `Record` holds the players, the history and the outcome.
- A `Tournament` plays every board, every number of players, every _seat order_ of distinct agents
  of the lineup (the first seated moves first) and every seed, under one end rule. A board and a
  number of players that the rule does not allow play no game, and `Tournament::excluded` lists
  them with the reason. Games are aggregated into one `Matchup` per board, number of players and
  set of agents: each agent's wins, draws and losses, its results when it moved first, the first
  player's wins, the moves, and the number of distinct games and distinct openings (the first 4
  moves, `OPENING`). The tally does not depend on the order of the games, so they may be played in
  parallel.

The command:

```text
arena [--agents random,greedy,search] [--boards 3x3,5x5,9x6] [--players 2,3] [--seeds 16]
      [--first-seed 0] [--rule elimination] [--threads N] [--format table|csv|markdown]
arena --suite quick|full [--rule elimination] [--threads N] [--format table|csv|markdown]
```

`--rule` is `elimination` (the default, as in the game), `most-chips`, `one-owner`,
`fixed-horizon:H` or `misere`; the boards and numbers of players it leaves out are reported on
standard error, and a run with no game left fails. The two suites play `random`, `greedy`,
`search:1000` and `search:10000` on the 3×3, 5×5 and 9×6 grids with 2 players and the 5×5 grid
with 3 players, with seeds 0 to 3 (`quick`, 240 games) or 0 to 63 (`full`, 3,840 games). A suite
fixes the agents, boards, players and seeds, but not the rule. The games are spread over
`--threads` threads, each with its own agents, and the results do not depend on the number of
threads. `--format markdown` prints the rule, a summary (for 2 players, a matrix of the games each
agent won against each other; for more, each agent's share of the wins) and a table of every
matchup with a 95% Wilson interval for each win rate.

**Reading and regenerating the results.** [algorithm-results.md](algorithm-results.md) holds the
generated tables and their discussion, and [algorithm-results/](algorithm-results/README.md) the
CSV files and node rates, with the commands that regenerate them. The suite results depend only on
the code, the seeds and the rule, so a changed CSV means the agents play differently. The full
suite was measured under Most chips, before the end rules existed; the code reproduces those CSV
files byte for byte with `--rule most-chips`. Under Elimination only the quick suite has been run.

## Performance

These figures were measured on the owner's laptop (aarch64-darwin, 10 threads), in a release build;
they depend on the machine and its load. The sources are the tables of
[algorithm-results.md](algorithm-results.md) and the files of
[algorithm-results/search-speed/](algorithm-results/README.md).

- **Node rate.** The `search_speed` example searches positions from games between Greedy players
  under Most chips, on one thread. On 9×6 the rate falls from about 2.7M nodes/s after 2 moves to
  about 0.2M after 80, because later boards hold more chips and take longer to stabilize; over all
  positions it is 0.46M–1.01M nodes/s depending on the board and budget. A move of `search:10000`
  on 9×6 takes 4 to 56 ms.
- **Depth.** On 9×6, 1,000 nodes complete only depth 1 for most of the game, and 10,000 nodes
  depth 2 early and mostly 3 later. On 3×3, 10,000 nodes reach depth 6 to 7 early in the game.
- **In the browser.** In headless Chrome (Google Chrome on the same laptop, the release WebAssembly
  build), on positions from games between Greedy players under Elimination, 3 seeds each: the
  computer's 500 ms reach depth 4 (3 to 5) on 9×6 and depth 5 (6 once) on 5×5, at 0.2M–0.9M nodes
  in 500 ms, the same depths as before the study was added (and the native node counts of
  `search_speed` are identical). A second of study (`study_depth` natively, `Study` in the browser)
  completes 2 steps (4 plies) on 5×5 throughout (step 2 in 60–110 ms, step 3 never within the
  second) and on 9×6 after 2 and 6 moves (step 2 in 0.6–0.8 s in Chrome, 0.5–1.0 s natively), but
  only 1 step (2 plies, a few ms) on 9×6 after 12, 24 and 40 moves.
- **Suites.** The quick suite takes about 17 s on 10 threads (17.0 s under Elimination, 17.9 s
  under Most chips, at the merge of the end rules); the full suite under Most chips 253.5 s.
- **Where the time goes.** An earlier profile found most of it in three places: allocating the
  engine's board maps (each move played is a new game value), stabilization, and evaluating every
  child to order the moves.

## Strength

Under Most chips (full suite, 128 games per pair), the agents are strictly ordered on every board
with two players: `search:10000` > `search:1000` > `greedy` > `random`, the stronger agent of each
pair winning 84–100% of the games. With three players on 5×5 the order holds but the margins are
smaller. Under Elimination, the quick suite gave the same 2-player results as under Most chips, in
shorter games. [algorithm-results.md](algorithm-results.md) has the tables, their caveats
(repeated openings make the intervals too narrow; every opponent but Random shares the evaluation)
and the discussion of where Search loses.

## Tests

The tests are property tests ([tests/properties](../crates/ai/tests/properties/main.rs), proptest)
over random games, plus a few positions made by hand and unit tests of the command. Random setups
come from [support.rs](../crates/ai/tests/properties/support.rs), which draws every end rule
(a fixed horizon among those the board allows) and keeps the setups the engine accepts.

- [agents.rs](../crates/ai/tests/properties/agents.rs): the law of agents for every agent of the
  roster, under every end rule, on grids, hexagonal grids and grids with holes up to 4 × 4 with 2
  to 4 players (`every_agent_obeys_the_law_on_grids`, `_on_hex_grids`, `_on_grids_with_holes`);
  Greedy takes a win in one; uniform choices reach every tie and only ties; the sort is stable; the
  evaluation is invariant under transposition.
- [search.rs](../crates/ai/tests/properties/search.rs), on grids up to 3 × 3 with 2 or 3 players
  under every end rule, against a plain minimax written from the definition: alpha-beta is minimax,
  and a final value (exact or decisive) is the value one depth deeper, with the same move;
  iterative deepening plays alpha-beta's move at the depth it reaches, within its budget, stops
  early only when it must, and stops at the first final value; the same under a time budget, on a
  deterministic ticking clock; the search is a function of seed and budget; it takes a win in one
  under any budget and avoids a loss in two at depth 2, where being put out counts as a loss (these
  last three on grids up to 4 × 4 with 2 to 4 players). Positions made by hand, under Most chips (under Elimination some of their moves would
  end the game): the only winning move on a 2 × 3 grid, the only safe move there (which Greedy
  misses), and a 3 × 3 position with three players where a skipped player makes the root move twice
  in a row, which a search assuming the next seat always moves gets wrong. Under Elimination, a
  3 × 2 position with three players where some moves let the next player put the mover out, which
  the search to depth 2 avoids under every seed tried.
- [study.rs](../crates/ai/tests/properties/study.rs), on the same small setups under every end
  rule (2 steps only with 2 players), against a minimax over steps written from the definition: for
  any viewer, a ranking lists every legal move once, each with the minimax value of the game after
  it at the remaining horizon, in strictly ordered runs of equal values, best first for the player
  to move; each line is legal, ends at a decided position or on the horizon, and is valued there as
  its move; exactly the first moves and the first move of each of the first runs have a spread,
  the least and the greatest value of the move's replies, its least the move's value when another
  player replies; the ranking is the same for the same seed and, under a
  node budget, either the same or `Exhausted`; an expansion of any node has the values of the same
  minimax, a node within the horizon has its best move's value and its parent's line goes on with
  that move, a node beyond it is studied one step deep, and `reach` says which without searching
  (within stays within one step deeper); a decided node and an illegal move are refused; for the player to move, the first move and value are `alpha_beta_in_steps`'s; a final
  ranking is the same one step deeper. By hand: on the 2 × 3 position, the only winning move comes
  first for either viewer, won or lost in one ply.
- [arena.rs](../crates/ai/tests/properties/arena.rs): under every end rule, a game is a function of
  its seed and replays through the engine to its recorded outcome, and fails exactly when the
  engine refuses its setup; a tournament leaves out exactly the boards and numbers of players the
  rule refuses, plays each other game once, and accounts for every game once, crediting each result
  to the agent that played it; the tally does not depend on the order of the games.
- `mod tests` of [bin/arena.rs](../crates/ai/src/bin/arena.rs): every suite parses; the 2-player
  matrix accounts for every game of a pair; the number of threads does not change the results.

The engine's own tests check `End::outcome` against the final board under every rule
(`the_outcome_agrees_with_the_final_board` in
[rules.rs](../crates/engine/tests/properties/rules.rs)). `cargo test --workspace`, and so
`nix flake check`, runs all of them. The binding `computerMove` has its own property tests in
`mod tests` of [computer.rs](../crates/wasm/src/computer.rs), on a clock that ticks a millisecond
per reading: its move is legal and a function of the request, and a finished game, an illegal
history and a rejected setup are reported. The binding `Study` has its own in `mod tests` of
[analysis.rs](../crates/wasm/src/analysis.rs), on the same clock: each step ranks every legal move
once, one step deeper than the last, and a move that ends the game is scored as won or lost in one
ply for the viewer; every position named is reported once over the study, with the board, what
follows and the effect the engine's preview gives; an expansion within the horizon has its best
move's score; a path off the board is refused; a finished game, a viewer who is not a player and a
rejected setup are reported; a step out of time changes nothing; an expansion keeps to its time,
all the depths it tries sharing one deadline.
The crate is built for WebAssembly as a dependency of
the bindings (`scripts/build-wasm`, and so the flake's web build); no test runs it there.

## Limits

- **One evaluation for every rule.** The evaluation scores chips and critical vertices, as for a
  game won on chips, whatever the end rule. The search reads every end, and who is out, from the
  engine, so it never misjudges a decided position, but its estimates ignore the rule: under Misère a critical vertex
  is also a way to lose, and under a fixed horizon the number of moves left matters.
- **Paranoia.** With three or more players the search assumes the others play against it. They do
  not, so it plays too defensively; the measured margins with three players are smaller.
- **Shallow on large boards.** On 9×6, 1,000 nodes buy depth 1 for most of a game, where Search
  chooses as Greedy does up to tie-breaking. There is no transposition table, no ordering of the
  root by the previous depth's best move, and no quiescence search at chain reactions.
- **Measured against itself.** Greedy and both searches share the evaluation, so the suites measure
  the value of depth under it, not its quality. Random is beaten in 92–100% of games and shows
  nothing more.
- **Timed only in the browser.** The time budget is tested on a simulated clock; `BrowserClock`
  itself runs only in the browser, and has been checked there by hand, not by a test.
- **One strength.** The browser offers one budget; choosing a strength is a later item.
- **Shallow analysis.** A second of study reaches 2 steps (4 plies) on 5×5 and early on 9×6, and
  only 1 step (2 plies) on 9×6 after a dozen moves (see [Performance](#performance)), so its scores
  are estimates at a short horizon for most of a game, and the move it ranks first need not be the
  move the computer, searching plies under its own time budget, plays. Each step searches every root
  move in the full window, with no transposition table, so it costs several times a search of the
  same depth.
