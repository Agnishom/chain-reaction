+++
title = "Does hot-seat play look and feel right?"
kind = "question"
status = "open"
depends_on = ["play-hotseat"]
+++

# Does hot-seat play look and feel right?

For the owner to try (`nix run`, or `npm run dev` in `web/`). Points the build left open:

- The final board of a never-ending stabilization shows its overfull vertices (a burst with the
  count), since that board is not stable. Is that the right look?
- Chips do not travel between cells during the animation; firing and captures are flashes and
  outlines.
- The theme follows the system setting; there is no toggle.
- The game-over banner sits between the scoreboard and the board.
- The player colours were adjusted for contrast in the light theme (ochre instead of orange).

See [the entry](../entries/2026-12-23-hotseat-slice.md).
