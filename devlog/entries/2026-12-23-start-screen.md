+++
title = "A start screen decides the mode"
date = 2026-12-23
tags = ["web", "network", "decisions"]
items = ["start-screen", "play-online"]
+++

# A start screen decides the mode

The owner revised the seat decision of [online play](2026-12-23-online-play.md) and asked for a
start screen:

- **One player per device online.** The host takes the first seat and each guest the next open
  one; the "here or open" toggles go. The protocol keeps its general seat choices; only the UI
  narrows them.
- **The start screen** shows the setup (defaults 9×6 and 2 players, adjustable) with *Play here*
  and *Host online*; *Against the computer* is added once the algorithm exists. One click still
  starts a game, as the preamble's "easy start" asks.
- **No setup in the URL.** At first the setup query was to prefill the start screen; the owner
  then dropped it, since the setup never matters online (the host sends it over iroh). URLs are
  the page, or the page and `#join=<ticket>`; the start screen remembers the last choices in
  local storage. A join link skips the start screen. A toolbar button returns to it, leaving an
  online game.

The design note is updated ([docs/design/online.md](../../docs/design/online.md)).
