+++
title = "Play with others over the network"
kind = "feature"
status = "done"
depends_on = ["play-hotseat", "network-protocol", "iroh-relays"]
+++

# Play with others over the network

Peer to peer with iroh; joining by sharing a link or ticket.

**Done (2026-12-23).** A globe button in the toolbar opens a lobby; the host marks seats here or
open and shares a `#join=<ticket>` link. Checked in Chrome through the public relays: a guest
joined, captures showed the same on both sides, a reloaded guest got its seat and the game back,
and a closed guest showed as disconnected. Follow-ups: [online-review](online-review.md),
[online-seat-control](online-seat-control.md), [online-host-resume](online-host-resume.md),
[deploy-web](deploy-web.md). See [the design](../../docs/design/online.md).
