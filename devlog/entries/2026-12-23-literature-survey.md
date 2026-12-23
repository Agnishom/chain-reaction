+++
title = "Literature survey: what is known about the game"
date = 2026-12-23
tags = ["theory", "literature"]
items = ["literature-survey", "thm-trees", "winner-complexity", "cite-literature", "compare-end-rules"]
+++

# Literature survey: what is known about the game

Four agents searched the web from different angles (the game itself, chip-firing without a sink,
parallel chip-firing, coloured and competitive variants), and four more checked their sources;
a ninth wrote the synthesis. The full results, with every source and how it was verified,
are kept in [docs/literature-survey.md](../../docs/literature-survey.md). Tags: **read** (statement read in the source), **second-hand**,
**snippet** (search result only), **ours** (our own deduction).

## Short answer

Partly. One move at a time, the game is textbook chip-firing without a sink, and our findings
on firing are classical. The game as a whole has a studied uncoloured ancestor with our end rule,
but our exact game (owners, captures, placing only on empty or own vertices, any number of
players) has no published theory: no results on who wins, no complexity results, no solved
boards.

## What applies directly

- **The order of firing does not matter** for chip counts and odometers: Klivans, *The
  Mathematics of Chip-Firing* (CRC 2018), Thm 2.2.2 (read); Holroyd, Levine, Mészáros, Peres,
  Propp and Wilson, "Chip-firing and rotor-routing on directed graphs" (2008), Lemma 2.2 (read),
  which is our least action statement, for digraphs with no sink; Fey, Levine and Peres (J. Stat.
  Phys. 2010), Lemma 2.3 (read). Björner, Lovász and Shor (Eur. J. Combin. 1991) is the primary
  source but was not read; cite it through Klivans. **Owners are not covered anywhere**: our
  argument (only the mover's chips move) and theorem `Board.play_eq_of_isMove` appear to be new.
  Chips with identities can break confluence (labelled chip-firing, Hopkins, McConville and Propp,
  2017), so the single moving colour matters.
- **Endless iff every vertex fires**: Klivans, Lemmas 2.3.1 and 2.3.2 and Cor 2.3.3 (read).
- **The bounds on chips**: Klivans, Thm 2.3.6, after Björner, Lovász and Shor (read): more than
  2m − n chips never stabilize, fewer than m always do, and in between both happen. So our game
  ends at a move in the window [m, 2m − n + 1] (ours).
- **Parallel chip-firing** (our waves) is eventually periodic, with period 1 or 2 on trees
  (Bitar and Goles, 1992; snippet) but exponentially long periods on some graphs (Kiwi,
  Ndoundam, Tchuente and Goles, 1994; second-hand). Jiang (arXiv:1003.0943, Prop 2.5; read): an
  orbit is periodic iff every vertex fires equally often in it.

## The game itself

- **History.** *Hexplode* (Jane Ansell, PCW magazine, 1983, per a fan page) has our rules of
  placement, thresholds and capture; Wikipedia's article on the abelian sandpile model mentions
  it. Later versions (Critical Mass, 1984; *Atoms*, Amiga 1992; *Chain Reaction*, Atari ST 1992
  and Android) all end by **elimination**, not by an endless stabilization. The xchain manual
  says "whoever goes first has quite an advantage".
- **The uncoloured toppling game** (G. Puleo, Illinois REGS problems, 2010/11; Bonato,
  Kinnersley and Prałat, DMTCS 16(3), 2014; read): chips go anywhere, no owners, two players, and
  the mover wins an endless stabilization, as with us. Known: the length window above (on a tree
  the length is exactly n − 1, so parity decides); bounds on the length on complete graphs when
  one player prolongs and the other shortens the game; a conjecture that player 1 wins on every
  complete graph Kₙ, proved for odd n and checked by computer for small even n.
- **"Chaos"** (MathOverflow question 30251, 2010; read): our mechanic for two players, but the
  winner is whoever colours the whole graph. Player 1 wins on Kₙ, player 2 on the path of three
  vertices.
- **Complexity**: nothing for any version. Predicting a sandpile is P-complete on lattices of
  dimension 3 or more (Moore and Nilsson, 1999). Deciding the winner of our game is in PSPACE
  (ours: at most 2m − n + 1 moves, each decided by simulation within polynomially many firings,
  by Klivans, Lemma 2.4.4).
- **AI**: only hobby projects (minimax, Monte Carlo tree search, an AlphaZero tutorial); no board
  of any size is solved.

## Where the project could contribute

- **Who wins, on any family of graphs.** Trees are easy (ours): a game on a tree always lasts
  n − 1 moves, so the winner is fixed by the number of players and n
  ([item](../plan.md#thm-trees)). Cycles, complete graphs and grids are open.
- **Order independence with owners**, and its formalization: no prior formalization was found
  (not searched for specifically).
- **Complexity** of deciding the winner ([item](../plan.md#winner-complexity)).
- **The end rule**: the historical games end by elimination, which supports including it among
  [the candidates](../plan.md#compare-end-rules), and first-player advantage is folklore.

## A correction to the survey

The synthesis reads our finding that vertices can be empty in an endless stabilization as
"some vertex is empty at every moment", and objects that every vertex fires infinitely often.
Our claim is that at every moment *some* vertex is empty (which vertex varies), as in
`firstMoveK₂_owner`; that is consistent with every vertex firing.

## Reading list

1. Klivans, *The Mathematics of Chip-Firing*, ch. 2 (author's PDF:
   <https://www.dam.brown.edu/people/cklivans/Chip-Firing.pdf>).
2. Bonato, Kinnersley and Prałat, "Toppling numbers of complete and random graphs", DMTCS 16(3)
   (2014), <https://dmtcs.episciences.org/2084>.
3. REGS problem page "Games built on chip-firing", <http://dwest.web.illinois.edu/regs/gamechip.html>.
4. MathOverflow 30251, "Who wins this two-player game based on the sandpile model?".
5. Holroyd et al., arXiv:0801.3306, Lemma 2.2.
6. Bond and Levine, "Abelian networks I", SIAM J. Discrete Math. 30 (2016), arXiv:1309.3445.
