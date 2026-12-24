# Strength of the agents: results

This page records how strong the agents of `crates/ai` are against each other, as the preamble asks
("strength is measured, not asserted"). The agents and the match runner are described in
[algorithm.md](algorithm.md), and the decisions behind them in
[design/algorithm.md](design/algorithm.md). The raw data is in
[algorithm-results/](algorithm-results/). It is generated, and the section "Reproducing" below says
how to generate it again.

## End rules

The agents were first measured before the game had [end rules](design/end-rules.md). Every game
then ended when a stabilization never ended (its mover won) or when nobody could add a chip (most
chips won): the rule now called **Most chips**. The game's default rule is now **Elimination**,
and the arena takes the rule as `--rule` (default `elimination`).

- The [full suite](#full-suite-under-most-chips-as-generated), its discussion and the
  [speed of the search](#speed-of-the-search) were measured under Most chips. When the end rules
  were merged with the algorithm, the arena was run again with `--rule most-chips`: it reproduced
  both CSV files of that time byte for byte (`full-most-chips.csv` and `quick-most-chips.csv`,
  then named `full.csv` and `quick.csv`). So those results still describe the agents under
  Most chips.
- The [quick suite under Elimination](#quick-suite-under-elimination-as-generated) is the only
  measurement under the default rule so far. The full suite has not been run under it, nor under
  One owner, a fixed horizon or Misère.

## What was measured

**Agents.** Four agents, all deterministic given a seed:

- `random`: a uniformly random legal move.
- `greedy`: plays every legal move and keeps the one whose result scores best under the
  evaluation. Ties are broken by the seeded generator.
- `search:1000` and `search:10000`: alpha-beta search with iterative deepening, using the same
  evaluation as Greedy. The budget is 1,000 or 10,000 *nodes* per move, where a node is one move
  the search plays. With three players the search uses the paranoid reduction: it assumes both
  other players play against it.

**Suites.** The arena (`crates/ai/src/bin/arena.rs`) has two named suites. Both play the four
agents above on the same boards:

- 3×3, 5×5 and 9×6 grids with 2 players;
- the 5×5 grid with 3 players.

They differ only in their seeds:

| suite   | seeds   | games | wall time, Most chips                       | wall time, Elimination |
| :------ | :------ | ----: | :------------------------------------------ | :--------------------- |
| `quick` | 0 to 3  |   240 | 17.7 s (17.9 s at the merge) on 10 threads  | 17.5 s on 10 threads   |
| `full`  | 0 to 63 | 3,840 | 264.8 s (253.5 s at the merge) on 10 threads | not run                |

The quick suite's games are the first games of the full suite's. It is for frequent checks; its
samples are small (8 games per pair of agents), so its intervals are wide.

**Matchups.** With *k* players, every set of *k* distinct agents is a *matchup*. A matchup plays
every *seat order* (each of the *k*! orders, the first agent moving first) once with every seed.
So a 2-player matchup has 2 × 64 = 128 games, and a 3-player one has 6 × 64 = 384. Each agent
moves first in exactly 1/*k* of its matchup's games.

**Columns.**

- *win%*: the agent's wins as a share of the matchup's games.
- *95% interval*: the Wilson score interval for that share. It assumes the games are independent
  trials, which holds only roughly (see "Caveats").
- *wins moving 1st*: the agent's wins in the games where it moved first, out of those games.
- *1st player win%*: the share of the matchup's games won by whoever moved first.
- *mean moves*: the mean number of moves in a game, counting the moves of all players.
- *distinct games* and *distinct openings*: the number of distinct games of the matchup, and of
  distinct openings (the first 4 moves). Two games, or openings, are distinct when their seat
  orders or their moves differ.

**Draws.** None of the 3,840 games of the full suite under Most chips was drawn, nor any of the 240
games of the quick suite under Elimination.

## Reproducing

- **Commit.** The Most chips results and the node rates were first produced on the branch
  `ai-baselines`. The agents' moves have not changed since commit `e9bf8bb`, where the suites
  were first run: a later change made the search stop deepening once its value is a win or a loss,
  which changes the nodes it spends but not its moves (see `crates/ai/src/search.rs`), and the
  CSV's results are the same, game for game. The merge of that branch into main, which added the
  end rules to the arena, reproduced both Most chips CSV files byte for byte, and produced the
  Elimination results. The Elimination results were generated again when the search came to
  count a position where it is out as lost (see [algorithm.md](algorithm.md#the-evaluation)):
  three of the four 3-player matchups changed, every 2-player game stayed the same, and the Most
  chips files, where nobody is ever out, cannot change. The node rates were not measured again.
- **Machine.** The owner's laptop, aarch64-darwin, with 10 threads.
- **Commands.** Run from the repository root:

  ```sh
  nix develop -c cargo build --release -p chain-reaction-ai --bin arena --example search_speed
  ./target/release/arena --suite quick --format csv > docs/algorithm-results/quick-elimination.csv
  ./target/release/arena --suite quick --format markdown   # "Quick suite under Elimination" below
  ./target/release/arena --suite full --rule most-chips --format csv  > docs/algorithm-results/full-most-chips.csv
  ./target/release/arena --suite quick --rule most-chips --format csv > docs/algorithm-results/quick-most-chips.csv
  ./target/release/arena --suite full --rule most-chips --format markdown   # "Full suite under Most chips" below
  for b in 3x3 5x5 9x6; do for n in 1000 10000; do
    ./target/release/examples/search_speed $n $b > docs/algorithm-results/search-speed/$b-$n.txt
  done; done
  ```

- **What should repeat.** The suite results are a function of the code and the seeds, not of the
  machine or the number of threads (`--threads N`). A unit test checks that the results do not
  depend on the number of threads. The wall times and the node rates depend on the machine and
  its load.

## Quick suite under Elimination, as generated

This section is the output of `./target/release/arena --suite quick --format markdown`, unchanged.
With two players, each matrix cell is the number of games that the row's agent won against the
column's agent. With three players, a share of 1/3 is what an agent wins if it is no better than
the others. With 8 games per pair, these samples are small: read the intervals.

**End rule:** `elimination`.

**3×3, 2 players:** the games, of 8 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 0 | 0 | 0 |
| `greedy` | 8 | – | 0 | 1 |
| `search:1000` | 8 | 8 | – | 1 |
| `search:10000` | 8 | 7 | 7 | – |

**5×5, 2 players:** the games, of 8 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 0 | 0 | 0 |
| `greedy` | 8 | – | 0 | 0 |
| `search:1000` | 8 | 8 | – | 3 |
| `search:10000` | 8 | 8 | 5 | – |

**9×6, 2 players:** the games, of 8 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 0 | 0 | 0 |
| `greedy` | 8 | – | 2 | 0 |
| `search:1000` | 8 | 6 | – | 0 |
| `search:10000` | 8 | 8 | 8 | – |

**5×5, 3 players:** the share of the games, of 24 per matchup, that each agent won.

| matchup | random | greedy | search:1000 | search:10000 | 1st player win% |
|:--|--:|--:|--:|--:|--:|
| random, greedy, search:1000 | 4.2% | 25.0% | 70.8% | – | 41.7% |
| random, greedy, search:10000 | 4.2% | 16.7% | – | 79.2% | 33.3% |
| random, search:1000, search:10000 | 4.2% | – | 16.7% | 79.2% | 37.5% |
| greedy, search:1000, search:10000 | – | 12.5% | 41.7% | 45.8% | 45.8% |

**Every matchup.** An opening is the first 4 moves of a game; games and openings are distinct when their seat orders or their moves differ.

| board | players | agent | games | wins | draws | losses | win% | 95% interval | wins moving 1st | 1st player win% | mean moves | distinct games | distinct openings |
|:--|--:|:--|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 3×3 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 11.5 | 8 | 8 |
|  |  | greedy | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 3×3 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 9.8 | 8 | 8 |
|  |  | search:1000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 3×3 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 10.0 | 8 | 8 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 3×3 | 2 | greedy | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 12.5 | 8 | 8 |
|  |  | search:1000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 3×3 | 2 | greedy | 8 | 1 | 0 | 7 | 12.5 | 2.2–47.1 | 1/4 | 62.5 | 12.6 | 8 | 8 |
|  |  | search:10000 | 8 | 7 | 0 | 1 | 87.5 | 52.9–97.8 | 4/4 |  |  |  |  |
| 3×3 | 2 | search:1000 | 8 | 1 | 0 | 7 | 12.5 | 2.2–47.1 | 1/4 | 62.5 | 13.4 | 8 | 8 |
|  |  | search:10000 | 8 | 7 | 0 | 1 | 87.5 | 52.9–97.8 | 4/4 |  |  |  |  |
| 5×5 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 38.0 | 8 | 8 |
|  |  | greedy | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 30.5 | 8 | 8 |
|  |  | search:1000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 24.2 | 8 | 8 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 2 | greedy | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 41.5 | 8 | 8 |
|  |  | search:1000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 2 | greedy | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 41.0 | 8 | 8 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 2 | search:1000 | 8 | 3 | 0 | 5 | 37.5 | 13.7–69.4 | 2/4 | 62.5 | 43.6 | 8 | 6 |
|  |  | search:10000 | 8 | 5 | 0 | 3 | 62.5 | 30.6–86.3 | 3/4 |  |  |  |  |
| 9×6 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 79.5 | 8 | 8 |
|  |  | greedy | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 9×6 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 94.2 | 8 | 8 |
|  |  | search:1000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 9×6 | 2 | random | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 91.5 | 8 | 8 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 9×6 | 2 | greedy | 8 | 2 | 0 | 6 | 25.0 | 7.1–59.1 | 1/4 | 50.0 | 95.2 | 8 | 7 |
|  |  | search:1000 | 8 | 6 | 0 | 2 | 75.0 | 40.9–92.9 | 3/4 |  |  |  |  |
| 9×6 | 2 | greedy | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 91.5 | 8 | 7 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 9×6 | 2 | search:1000 | 8 | 0 | 0 | 8 | 0.0 | 0.0–32.4 | 0/4 | 50.0 | 96.8 | 8 | 6 |
|  |  | search:10000 | 8 | 8 | 0 | 0 | 100.0 | 67.6–100.0 | 4/4 |  |  |  |  |
| 5×5 | 3 | random | 24 | 1 | 0 | 23 | 4.2 | 0.7–20.2 | 1/8 | 41.7 | 41.4 | 24 | 24 |
|  |  | greedy | 24 | 6 | 0 | 18 | 25.0 | 12.0–44.9 | 3/8 |  |  |  |  |
|  |  | search:1000 | 24 | 17 | 0 | 7 | 70.8 | 50.8–85.1 | 6/8 |  |  |  |  |
| 5×5 | 3 | random | 24 | 1 | 0 | 23 | 4.2 | 0.7–20.2 | 1/8 | 33.3 | 41.5 | 24 | 24 |
|  |  | greedy | 24 | 4 | 0 | 20 | 16.7 | 6.7–35.9 | 1/8 |  |  |  |  |
|  |  | search:10000 | 24 | 19 | 0 | 5 | 79.2 | 59.5–90.8 | 6/8 |  |  |  |  |
| 5×5 | 3 | random | 24 | 1 | 0 | 23 | 4.2 | 0.7–20.2 | 1/8 | 37.5 | 43.6 | 24 | 24 |
|  |  | search:1000 | 24 | 4 | 0 | 20 | 16.7 | 6.7–35.9 | 1/8 |  |  |  |  |
|  |  | search:10000 | 24 | 19 | 0 | 5 | 79.2 | 59.5–90.8 | 7/8 |  |  |  |  |
| 5×5 | 3 | greedy | 24 | 3 | 0 | 21 | 12.5 | 4.3–31.0 | 3/8 | 45.8 | 43.0 | 24 | 22 |
|  |  | search:1000 | 24 | 10 | 0 | 14 | 41.7 | 24.5–61.2 | 4/8 |  |  |  |  |
|  |  | search:10000 | 24 | 11 | 0 | 13 | 45.8 | 27.9–64.9 | 4/8 |  |  |  |  |

### Reading the quick suite under Elimination

These figures were read off the tables above and the CSV files; they are not generated.

- **Two players: the same results as under Most chips.** In every 2-player pairing of the quick
  suite, each agent won exactly as many games under Elimination as under Most chips (compare
  `quick-elimination.csv` with `quick-most-chips.csv`). The games are shorter: the mean length
  over all pairings is 11.6 moves instead of 12.8 on 3×3, 36.5 instead of 42.2 on 5×5, and 91.5
  instead of 96.4 on 9×6, because a game now ends as soon as the loser owns no chips, where under
  Most chips the loser could place again at an empty vertex. The games against `random` shorten
  the most (by up to 17.8 moves, `random` against `greedy` on 9×6); the games between the other
  agents by at most 3.2 moves.
- **Three players: the order mostly holds, the margins move.** On 5×5 with 3 players,
  `search:10000` won the most games in every matchup it played, and `random` the fewest in every
  matchup it played. Each agent's share moved by up to 25 points from the quick suite under Most
  chips: in the matchup of `random` and both searches, `search:1000` won 16.7% (4 of 24, interval
  6.7–35.9%) under Elimination and 41.7% (10 of 24, interval 24.5–61.2%) under Most chips, and
  `search:10000` 79.2% (19 of 24, interval 59.5–90.8%) against 54.2% (13 of 24). The intervals
  overlap; 24 games per matchup cannot tell whether the rule changed this.
- **What this does not show.** The evaluation was barely changed for Elimination: the search reads
  who won, and who is out, from the engine, under any rule, and counts being out as a loss, but the
  evaluation still estimates every other position by chips and critical vertices, as for a game
  won on chips. Whether that suits
  Elimination, or the other rules, has not been measured beyond these 240 games.

## Full suite under Most chips, as generated

This section is the output of
`./target/release/arena --suite full --rule most-chips --format markdown`. It was generated before
the arena had `--rule`, when the output had no first line naming the rule; that line was added
here when the rule became an option, and the rest is the output, unchanged (the merge reproduced
its CSV byte for byte).

**End rule:** `most-chips`.

**3×3, 2 players:** the games, of 128 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 10 | 0 | 0 |
| `greedy` | 118 | – | 15 | 4 |
| `search:1000` | 128 | 113 | – | 13 |
| `search:10000` | 128 | 124 | 115 | – |

**5×5, 2 players:** the games, of 128 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 1 | 1 | 0 |
| `greedy` | 127 | – | 14 | 2 |
| `search:1000` | 127 | 114 | – | 15 |
| `search:10000` | 128 | 126 | 113 | – |

**9×6, 2 players:** the games, of 128 per pair, that the row's agent won against the column's.

|  | random | greedy | search:1000 | search:10000 |
|:--|--:|--:|--:|--:|
| `random` | – | 0 | 0 | 0 |
| `greedy` | 128 | – | 20 | 1 |
| `search:1000` | 128 | 108 | – | 9 |
| `search:10000` | 128 | 127 | 119 | – |

**5×5, 3 players:** the share of the games, of 384 per matchup, that each agent won.

| matchup | random | greedy | search:1000 | search:10000 | 1st player win% |
|:--|--:|--:|--:|--:|--:|
| random, greedy, search:1000 | 2.6% | 28.6% | 68.8% | – | 35.9% |
| random, greedy, search:10000 | 2.3% | 20.1% | – | 77.6% | 33.6% |
| random, search:1000, search:10000 | 2.3% | – | 37.0% | 60.7% | 35.4% |
| greedy, search:1000, search:10000 | – | 21.4% | 29.4% | 49.2% | 40.4% |

**Every matchup.** An opening is the first 4 moves of a game; games and openings are distinct when their seat orders or their moves differ.

| board | players | agent | games | wins | draws | losses | win% | 95% interval | wins moving 1st | 1st player win% | mean moves | distinct games | distinct openings |
|:--|--:|:--|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 3×3 | 2 | random | 128 | 10 | 0 | 118 | 7.8 | 4.3–13.8 | 6/64 | 51.6 | 13.0 | 128 | 118 |
|  |  | greedy | 128 | 118 | 0 | 10 | 92.2 | 86.2–95.7 | 60/64 |  |  |  |  |
| 3×3 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 12.9 | 128 | 111 |
|  |  | search:1000 | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 3×3 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 12.8 | 128 | 110 |
|  |  | search:10000 | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 3×3 | 2 | greedy | 128 | 15 | 0 | 113 | 11.7 | 7.2–18.4 | 7/64 | 49.2 | 12.8 | 118 | 44 |
|  |  | search:1000 | 128 | 113 | 0 | 15 | 88.3 | 81.6–92.8 | 56/64 |  |  |  |  |
| 3×3 | 2 | greedy | 128 | 4 | 0 | 124 | 3.1 | 1.2–7.8 | 4/64 | 53.1 | 12.6 | 122 | 37 |
|  |  | search:10000 | 128 | 124 | 0 | 4 | 96.9 | 92.2–98.8 | 64/64 |  |  |  |  |
| 3×3 | 2 | search:1000 | 128 | 13 | 0 | 115 | 10.2 | 6.0–16.6 | 13/64 | 60.2 | 13.4 | 110 | 39 |
|  |  | search:10000 | 128 | 115 | 0 | 13 | 89.8 | 83.4–94.0 | 64/64 |  |  |  |  |
| 5×5 | 2 | random | 128 | 1 | 0 | 127 | 0.8 | 0.1–4.3 | 1/64 | 50.8 | 42.3 | 128 | 128 |
|  |  | greedy | 128 | 127 | 0 | 1 | 99.2 | 95.7–99.9 | 64/64 |  |  |  |  |
| 5×5 | 2 | random | 128 | 1 | 0 | 127 | 0.8 | 0.1–4.3 | 1/64 | 50.8 | 42.1 | 128 | 127 |
|  |  | search:1000 | 128 | 127 | 0 | 1 | 99.2 | 95.7–99.9 | 64/64 |  |  |  |  |
| 5×5 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 42.0 | 128 | 127 |
|  |  | search:10000 | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 5×5 | 2 | greedy | 128 | 14 | 0 | 114 | 10.9 | 6.6–17.5 | 8/64 | 51.6 | 41.6 | 128 | 45 |
|  |  | search:1000 | 128 | 114 | 0 | 14 | 89.1 | 82.5–93.4 | 58/64 |  |  |  |  |
| 5×5 | 2 | greedy | 128 | 2 | 0 | 126 | 1.6 | 0.4–5.5 | 1/64 | 50.0 | 41.2 | 128 | 45 |
|  |  | search:10000 | 128 | 126 | 0 | 2 | 98.4 | 94.5–99.6 | 63/64 |  |  |  |  |
| 5×5 | 2 | search:1000 | 128 | 15 | 0 | 113 | 11.7 | 7.2–18.4 | 11/64 | 55.5 | 43.6 | 128 | 44 |
|  |  | search:10000 | 128 | 113 | 0 | 15 | 88.3 | 81.6–92.8 | 60/64 |  |  |  |  |
| 9×6 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 97.8 | 128 | 128 |
|  |  | greedy | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 9×6 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 98.1 | 128 | 128 |
|  |  | search:1000 | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 9×6 | 2 | random | 128 | 0 | 0 | 128 | 0.0 | 0.0–2.9 | 0/64 | 50.0 | 96.9 | 128 | 128 |
|  |  | search:10000 | 128 | 128 | 0 | 0 | 100.0 | 97.1–100.0 | 64/64 |  |  |  |  |
| 9×6 | 2 | greedy | 128 | 20 | 0 | 108 | 15.6 | 10.3–22.9 | 9/64 | 48.4 | 96.4 | 128 | 45 |
|  |  | search:1000 | 128 | 108 | 0 | 20 | 84.4 | 77.1–89.7 | 53/64 |  |  |  |  |
| 9×6 | 2 | greedy | 128 | 1 | 0 | 127 | 0.8 | 0.1–4.3 | 1/64 | 50.8 | 95.5 | 128 | 45 |
|  |  | search:10000 | 128 | 127 | 0 | 1 | 99.2 | 95.7–99.9 | 64/64 |  |  |  |  |
| 9×6 | 2 | search:1000 | 128 | 9 | 0 | 119 | 7.0 | 3.7–12.8 | 4/64 | 49.2 | 98.1 | 128 | 44 |
|  |  | search:10000 | 128 | 119 | 0 | 9 | 93.0 | 87.2–96.3 | 59/64 |  |  |  |  |
| 5×5 | 3 | random | 384 | 10 | 0 | 374 | 2.6 | 1.4–4.7 | 7/128 | 35.9 | 42.8 | 384 | 371 |
|  |  | greedy | 384 | 110 | 0 | 274 | 28.6 | 24.4–33.4 | 42/128 |  |  |  |  |
|  |  | search:1000 | 384 | 264 | 0 | 120 | 68.8 | 63.9–73.2 | 89/128 |  |  |  |  |
| 5×5 | 3 | random | 384 | 9 | 0 | 375 | 2.3 | 1.2–4.4 | 7/128 | 33.6 | 42.5 | 384 | 370 |
|  |  | greedy | 384 | 77 | 0 | 307 | 20.1 | 16.4–24.3 | 21/128 |  |  |  |  |
|  |  | search:10000 | 384 | 298 | 0 | 86 | 77.6 | 73.2–81.5 | 101/128 |  |  |  |  |
| 5×5 | 3 | random | 384 | 9 | 0 | 375 | 2.3 | 1.2–4.4 | 7/128 | 35.4 | 44.0 | 384 | 368 |
|  |  | search:1000 | 384 | 142 | 0 | 242 | 37.0 | 32.3–41.9 | 50/128 |  |  |  |  |
|  |  | search:10000 | 384 | 233 | 0 | 151 | 60.7 | 55.7–65.4 | 79/128 |  |  |  |  |
| 5×5 | 3 | greedy | 384 | 82 | 0 | 302 | 21.4 | 17.5–25.7 | 35/128 | 40.4 | 43.3 | 384 | 138 |
|  |  | search:1000 | 384 | 113 | 0 | 271 | 29.4 | 25.1–34.2 | 49/128 |  |  |  |  |
|  |  | search:10000 | 384 | 189 | 0 | 195 | 49.2 | 44.3–54.2 | 71/128 |  |  |  |  |

## Reading the results under Most chips

The figures quoted from here on were read off the generated tables of the full suite above and its
CSV, under Most chips. They are not generated: when the results change, they must be checked again.

**Two players.** On every board, the four agents are strictly ordered: `search:10000` >
`search:1000` > `greedy` > `random`. In each pair the stronger agent wins between 84% and 100% of
the games, and the lower end of its 95% interval is above 77%. The closest pair is `search:1000`
against `greedy` on 9×6: 108 wins of 128, 84.4%, with interval 77.1–89.7%.

**Three players, 5×5.** The order holds in every matchup, but the margins are smaller than with
two players. In the matchup of `greedy`, `search:1000` and `search:10000`, `search:1000` (29.4%,
interval 25.1–34.2%) and `greedy` (21.4%, interval 17.5–25.7%) are barely separated: their
intervals overlap.

## First-player win rates and game lengths

In a matchup between agents of unequal strength, the first player's win rate mostly shows how
often the stronger agent wins. It is near 50% whenever the stronger agent wins nearly every game
from both seats. Two cases show something more:

- **3×3, between the two searches,** the first player won 60.2% of the games. `search:10000` won
  all 64 games in which it moved first, and 51 of the 64 in which it moved second. All 13 of
  `search:1000`'s wins came when it moved first. `greedy`'s 4 wins against `search:10000` also all
  came when it moved first. This suggests that on 3×3 moving first is an advantage between strong
  players. It is a conjecture: these agents are not perfect players, and we have not solved 3×3.
- **With 3 players on 5×5,** the first player won 33.6–40.4% of the games, against 33.3% if seats
  did not matter. The strongest agent's win rate barely depends on its seat. `search:10000` won
  101 of its 128 games as first mover (79%), and 77.6% overall with `random` and `greedy`.

On 5×5 and 9×6, Greedy's few wins against the searches are split between the two seats. For
example, on 9×6 `greedy` beat `search:1000` 9 times moving first and 11 times moving second. The
exception is `search:1000` against `search:10000` on 5×5: 11 of its 15 wins came when it moved
first.

The mean game lengths depend mostly on the board: about 13 moves on 3×3, 42 on 5×5 and 96 on 9×6
with 2 players, and 42–44 on 5×5 with 3 players. Games between the two searches are a little
longer than games between a search and Greedy: up to 1 move longer on 3×3, and about 2 moves
longer on 5×5 and 9×6.

## Speed of the search

The `search_speed` example searches positions from games between Greedy players, under Most chips.
It uses 4 seeds,
the positions after 2, 6, 12, 24, 40, 60 and 80 moves (where the game lasts that long), and
2 players. It reports the depth that iterative deepening completed and the nodes played per second
(release build, one thread):

| board | budget | nodes/s, all positions | completed depth, by moves already played                    |
| :---- | -----: | ---------------------: | :---------------------------------------------------------- |
| 3×3   |  1,000 | 0.46M (noisy: 18 ms in all) | 3 after 2 moves, 4 after 6; 1 after 12 (decided)       |
| 3×3   | 10,000 |                  0.74M | 6 after 2 moves, 7 after 6; 1 after 12 (decided)             |
| 5×5   |  1,000 |                  0.78M | 2 through 24 moves; after 40, 3 in one position, 1 in two (decided) |
| 5×5   | 10,000 |                  1.01M | mostly 3, 4 in two positions; after 40, 3 in one, 1 in two (decided) |
| 9×6   |  1,000 |                  0.57M | **1** through 60 moves; 2 in two positions after 80          |
| 9×6   | 10,000 |                  0.56M | mostly 2 for the first 24 moves, then mostly 3               |

*Decided* positions are those where depth 1 already finds a win or a loss. The search stops
there and plays no nodes, since a deeper search would give the same value and the same move.

The rate falls as the game goes on, from about 2.7M nodes/s after 2 moves to about 0.2M after
80 moves on 9×6, because later positions hold more chips and take longer to stabilize. So a move
of `search:10000` on 9×6 takes between 4 and 56 ms. This stage did not profile again. The
earlier profile of the search found most of the time in three places: allocating the engine's
board maps, stabilization, and evaluating every child to order the moves.

## Discussion

**Where Search fails to beat Greedy.** Search loses some games to Greedy in every 2-player setting:
`search:1000` loses 15, 14 and 20 of 128 on 3×3, 5×5 and 9×6, and `search:10000` loses 4, 2 and 1.
With three players, `search:1000` is barely ahead of `greedy` when `search:10000` also plays. We
think the reasons are these:

1. **The search is shallow.** On 9×6, 1,000 nodes do not complete depth 2 for most of the game:
   depth 2 needs about one node per move of the opponent after each move of the mover, roughly
   50 × 50 nodes early on. At depth 1 the search chooses as Greedy does, up to how ties are
   broken: it compares the same children by the same evaluation. So for most of a 9×6 game,
   `search:1000` *is* Greedy. Its 84% against Greedy must come from late positions, where fewer
   vertices are open to each player, depth 2 or 3 fits in the budget, and the game is decided. We
   have not checked this directly, for example by logging the depth reached in arena games.
2. **Chain reactions go past the horizon.** A move's stabilization can cross the whole board, and
   which player profits depends on the configuration several moves ahead. The evaluation (chips,
   safe vertices one chip short of firing, vulnerable ones) is static: it scores a position
   without looking at what the next chain reaction would do. A search of depth 2–3 then misjudges
   positions where a decisive chain reaction is 4 or more moves away. This fits 3×3, where
   `search:1000` reaches depth 3–4 in a game of about 13 moves and still loses 15 of 128 to
   Greedy, split evenly between the seats.
3. **Paranoia is a poor model of three players.** With three players the search assumes both
   opponents play against it. In fact each opponent plays for itself. The search then plays too
   defensively and passes up chances that would be safe against real, self-interested opponents.
   The two searches lose most of their 3-player margin when they meet each other and Greedy.
   That is consistent with this explanation, but it does not prove it; a max-n or
   best-reply search would test it.

**Goodhart's law.** Several things limit what these numbers show:

- **All the opponents share one evaluation.** Greedy and both searches use the same evaluation.
  So "Search beats Greedy" measures the value of depth under that evaluation, not the quality of
  the evaluation. A systematic flaw in the evaluation would be shared by every opponent in the
  suite and would not show up. An opponent independent of the evaluation would catch it, for
  example Monte Carlo tree search with random playouts, or human play.
- **Random is saturated.** Every agent other than Random beats it in 92–100% of games, so those
  rows only check that the agents are sane. They would not show a regression in strength.
- **The weights were not tuned,** neither on these seeds nor on any others (see
  [design/algorithm.md](design/algorithm.md)). If they are tuned later, the tuning should use other
  seeds, and its result should be checked on a range held out from both, for example
  `--first-seed 1000`. Otherwise the suite would measure fit to its own 64 seeds.
- **A node budget is not a time budget.** At equal nodes, a move costs about ten times more on
  9×6 late in the game than early on. The browser will use a time budget, so its strength can
  differ from these numbers.

**Caveats on the statistics.**

- **Openings repeat.** The agents other than Random are deterministic except for how they break
  ties, so games between them share openings. The *distinct games* and *distinct openings*
  columns count them. With two players on 3×3, the pairings of Greedy and the searches have
  110–122 distinct games of 128; on 5×5 and 9×6 all 128 are distinct. But in every such pairing,
  on every board, the 128 games have only 37–45 distinct openings (the first 4 moves, with the
  seat order). With three players, the matchup of Greedy and both searches has 384 distinct games
  but only 138 distinct openings.
- **So the intervals are too narrow,** most of all on 3×3, where some games repeat exactly. On
  the larger boards no game repeats, but games that share an opening are not independent trials
  either, so the intervals there may be somewhat too narrow too.
- **The 95% intervals are per row,** not corrected for the many comparisons in these tables.

**What would make Search stronger** (not done, and to be checked on held-out seeds):

- Spend the budget where it matters, for example by allotting nodes by the number of legal moves,
  or by using a time budget.
- Order the root moves by the previous depth's best move.
- Add a transposition table.
- Make the engine's configurations denser, so that more nodes fit in the same time.
- Extend the search at moves that set off a chain reaction (quiescence search).
