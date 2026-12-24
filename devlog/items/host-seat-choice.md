+++
title = "Choose your seat when hosting online"
kind = "feature"
status = "done"
depends_on = ["seat-choice", "reaction-preview"]
+++

# Choose your seat when hosting online

The *You play* choice (First, Second, … or Random) also applies to *Host online*: the host takes
the chosen seat and guests fill the others in join order. Design:
[play-vs-computer](../../docs/design/play-vs-computer.md#choosing-your-seat-2026-12-24). Waits for
`reaction-preview`, which is changing the start screen. A small change: one agent.

**Done (2026-12-24):** one shared *You play* select above *Against the computer* and *Host online*; the host takes the chosen seat (Random drawn when the game opens) and guests fill the open seats in join order. No protocol change; a new protocol property checks that the host can own any one seat. Checked in headless Chrome with a host tab (Second) and a guest tab through the public relays: the guest took the first seat and moved first, and moves went both ways.
