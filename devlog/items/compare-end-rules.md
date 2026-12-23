+++
title = "Which end rule is most natural?"
kind = "question"
status = "open"
depends_on = ["algorithm-baselines", "end-rules-choice"]
+++

# Which end rule is most natural?

The current rule: the mover wins a stabilization that never ends. Candidates to compare:

- **A. Mover wins** (current).
- **B. Literal loop rule** (the old one): the loop's single owner wins, else a draw. Nearly every
  game would be a draw (simulations, 2026-12-23).
- **C. Elimination** (the usual game): after everyone has moved, a player without chips is out;
  the last player left wins.
- **D. One owner:** the game ends when every chip is one player's, after each player has moved.
  With two players it is the same game as C, so compare it only with three or more.
- **E. Fixed horizon:** after a fixed number of turns, most chips (or most vertices) wins.
- **F. Misère:** the mover loses a stabilization that never ends.

Criteria: well defined (independent of the firing order, always ends, exactly checkable),
decisive (few draws), balanced (first-player win rate; the forced endless move on turn
2m − n + 1 decides by parity if nobody ends the game sooner), skill matters (stronger players
win more), game length, behaviour with three or more players, simplicity.

Method: the end rule as a parameter of the engine's setup (being built for the start screen,
[end-rules-choice](end-rules-choice.md), with A, C, D, E and F); random, greedy and search players;
fixed seeds on 3×3, 5×5 and 9×6 with 2 and 3 players; results in the devlog. Deferred by the
owner until after hot-seat play.
