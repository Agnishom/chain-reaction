+++
title = "Online play: decisions and a spike"
date = 2026-12-23
tags = ["network", "decisions"]
items = ["network-protocol", "play-online"]
+++

# Online play: decisions and a spike

The owner moved online play to the front of the queue and made two decisions:

- **The host is the hub.** Guests connect only to the host, which orders the moves and relays
  them. Every peer replays the whole history with the engine, so a guest trusts the host about
  who made a move, but never about whether it is legal.
- **Seats are "here" or "open".** The host marks each seat. A guest takes the next open seat, and
  the game starts when none is left, so hot-seat and online play mix.

A spike confirmed that iroh 1.7.0 builds for the browser in our toolchain and that two browser
endpoints talk through the public relays. The design, with the details the spike found, is in
[docs/design/online.md](../../docs/design/online.md).

These were my own calls, open to review: postcard frames, the version in a first `Hello` message
rather than in the ALPN, the host as the only sequencer, and per-tab secret keys, so that a guest
who reloads gets their seat back. Resuming the host after a reload is left for a follow-up.
