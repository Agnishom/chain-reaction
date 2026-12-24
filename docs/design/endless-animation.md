# Endless reactions keep going: design

As the owner asked on 2026-12-23. When a move's stabilization never ends, the animation no longer
stops. It keeps firing waves, and the game is declared over at the same moment as before.

## Decisions

- **The owner:** the animation of a stabilization that never ends keeps going, and the winner is
  declared as now. The game ends once every vertex has fired, which is the exact test (see the
  engine's `stabilization` module).
- **The lead's calls:**
  - **The engine gives the waves.** It gets a lazy, unbounded iterator of the waves that follow
    a board that never stabilizes. The UI asks it for one wave at a time, so it computes none
    itself and memory stays constant however long the page is left open.
    - Property tests check three things. Its waves continue the ones the stabilization reported,
      exactly where they stop: the game gives it from the board it ended on (built, 2026-12-24:
      the stabilization takes its own waves from the same iterator, started at the chip placed,
      so this is the natural cut). Every wave fires at least one vertex. Only the mover's chips
      move, so every vertex that holds chips stays the mover's.
    - The waves are eventually periodic: the board has finitely many configurations and each
      wave is determined by the one before. The literature has results on the period (see
      `docs/literature-survey.md` §2, finding (4)). An explainer might show the period later;
      the animation does not need it.
  - **The wasm handle** gives a cursor object: `next()` returns the next wave. Each playback,
    replays included, starts a fresh cursor.
  - **The UI:**
    - The game-over banner appears when every vertex has fired, as now. The reaction goes on
      behind it.
    - *Skip*, Escape and a click on the board stop the reaction on its current board. Skipped
      before the declared end, the move rests there and no reaction follows. Going home stops it
      too.
    - *Replay* plays the move again from the chip placed, and the reaction again does not stop.
    - The reaction pauses while the page is hidden.
    - With reduced motion it stops at the declared end, as now. Asked for during a reaction, it
      stops the reaction on its current board (the setting is read before each wave, since the
      reaction has no end).
    - **Pace** (2026-12-24, after review): every wave of the reaction is shown for 400 ms, a
      steady pace. The ramp of a move ends at 60 ms, which suits a burst capped at 5 s but turns
      an endless loop into a blur. 400 ms is slower than any wave of a move, so the loop can be
      followed, and longer than the 320 ms flash of a fired vertex, which then plays out each
      time: a vertex flashes at most two and a half times a second, below WCAG's three.
    - The fired vertices flash in the mover's colour, as during the move: the board keeps the
      mover's frame while the reaction goes on, although no one is to move.
    - The cells' accessible names describe the board the game ended on while the reaction goes
      on, not each wave, so that a focused cell is not announced again and again without end.
    - Escape meant for an open popover (the end rule, the invitation) closes it and does not stop
      the reaction.
  - **Online**, every peer animates the same waves, since they come from the same engine. This
    is only for show; the protocol does not change.
