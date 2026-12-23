module

public import ChainReaction.Graph
public import ChainReaction.Firing
public import ChainReaction.TurnBound
public import ChainReaction.Abelian
public import ChainReaction.Divergence
public import ChainReaction.Waves
public import ChainReaction.Owners
public import ChainReaction.Game
public import ChainReaction.Counterexamples

/-!
# Chain Reaction

The theory of the game Chain Reaction, as chip-firing with owners on a finite graph. The
terminology (chips, configuration, threshold, unstable, firing, stabilization, odometer, owner,
capture, move) is that of `docs/glossary.md`.

* `ChainReaction.Graph`: boards are Mathlib graphs, thresholds are degrees; grids.
* `ChainReaction.Firing`: configurations, firing, legal sequences, stabilization and divergence;
  the odometer formula and conservation of chips.
* `ChainReaction.TurnBound`: a stable configuration holds at most `2m - n` chips, so one with more
  diverges.
* `ChainReaction.Abelian`: least action, and the abelian property: every stabilization fires the
  same vertices equally often and ends in the same configuration; diverging or ending is a
  dichotomy.
* `ChainReaction.Divergence`: the exact test: on a connected graph, stabilization diverges iff some
  legal sequence fires every vertex.
* `ChainReaction.Waves`: firing in waves, as the engine does, is legal, and the engine's test
  terminates.
* `ChainReaction.Owners`: boards with owners; during a move from a stable board only the mover's
  chips move, so the order of firing does not affect the game.
* `ChainReaction.Game`: games as sequences of moves; each move adds one chip, so a game has at
  most `2m - n` moves, after which every move diverges.
* `ChainReaction.Counterexamples`: two proposed rules for ending the game, refuted on concrete
  boards.
-/
