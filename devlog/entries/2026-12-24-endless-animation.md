+++
title = "An endless reaction keeps going on screen"
date = 2026-12-24
tags = ["web", "engine"]
items = ["endless-animation"]
+++

The owner noticed that an endless reaction still stopped on screen when it was detected. It now
keeps going: the banner and the winner appear at the same moment as before (once every vertex has
fired), and the waves continue behind them, one every 400 ms.

- **Engine:** `stabilization::Waves`, an iterator holding only the graph, the mover and the
  board, so memory stays constant. `stabilize` takes its own waves from it, so the continuation
  is the reported waves by construction. `Game::reaction()` starts a fresh one after an endless
  end. A property checks, on every graph family and end rule, that it continues the reported
  waves, fires exactly the unstable vertices, keeps the chip count, captures nothing, and does not
  end within `3n` waves.
- **wasm:** a `Reaction` cursor with `next()`, independent of the game it came from.
- **Web:** the match plays the move, rests on the final board with the banner, then draws waves
  from the cursor. Skip, Escape and a click on the board stop it; Replay starts a fresh cursor;
  it pauses while the page is hidden and stops if reduced motion is turned on, even mid-reaction.
  Cells' accessible names stay on the board the game ended on, so a screen reader is not told
  every wave.

A review found seven issues, all fixed: the tests did not check that the reaction never ends,
two extra board clones per wave on the engine's hot path, fired cells not flashing during the
reaction, reduced motion read only once, a wrong duration in the architecture document, Escape
meant for a popover also stopping the reaction, and a focused cell's name changing every wave.
The steady 400 ms pace keeps each cell's flashes under three a second (WCAG 2.3.1).

Checked in headless Chrome on a 2×2 board: the board changed 118 times in 12 s after the banner,
cycling through 4 states; Escape, Skip, a board click, Replay, a hidden tab, Home and reduced
motion behaved as designed; no console errors.
