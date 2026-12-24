+++
title = "Playing against the computer"
date = 2026-12-24
tags = ["algorithm", "web"]
items = ["algorithm-baselines", "play-vs-algorithm", "docs-algorithm"]
+++

The algorithm branch is merged (`dafcc9d`): the agents play under every end rule and on every
board kind, the project has one seeded generator (`rand_chacha`), and `docs/algorithm.md`
describes the algorithm. The arena takes `--rule`; the quick suite was rerun under Elimination,
and the earlier full results reproduce byte for byte under `--rule most-chips`.

On top of it, the first vertical slice of playing against the computer, as the owner asked
("get some algorithm working; tuning can come later"). The start screen offers *Against the
computer*: you play first and every other seat is the computer, at one strength. The search runs
in a Web Worker with a time budget of about half a second, through a new `computerMove` binding;
its answer still goes through the page's engine like any move. Design:
[play-vs-computer](../../docs/design/play-vs-computer.md).

A review found nine issues, all fixed: a fault outliving its game, a failed worker being reused,
errors thrown while starting the worker being lost, a re-ask loop on an illegal answer, no
announcement that the computer is thinking, the worker never stopped, missing tests, a player who
is out being scored as an estimate rather than a loss under Elimination with three or more
players, and a wrong claim about draws in `docs/algorithm.md`. The scoring fix changed three of
the four 3-player matchups in the quick Elimination suite; the results were regenerated.

Checked in headless Chrome (the extension was not connected): on 5×5 the computer answers each
move; a 3×3 game under Elimination ended "Last player left. Blue square wins."; New game starts a
fresh worker; no console errors.
