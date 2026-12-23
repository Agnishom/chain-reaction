+++
title = "Let the host free a seat"
kind = "question"
status = "open"
depends_on = ["play-online"]
+++

# Let the host free a seat

The host cannot free a seat today. A guest who takes a lobby seat and stays connected keeps the
game from starting, and anyone with the link can fill every open seat, since endpoint ids cost
nothing. After the start, a guest who disconnects keeps their seat, as designed, so a guest who
leaves during their turn stops the game for good.

For the owner: should the host be able to reopen a seat before the start (a "kick"), or give a
disconnected seat to a player at the host's computer after the start? Either is a host event in
`chain-reaction-protocol` and a control in the lobby. See
[docs/design/online.md](../../docs/design/online.md).
