+++
title = "Online play: review findings fixed"
date = 2026-12-23
tags = ["network", "review"]
items = ["network-protocol", "play-online", "online-seat-control", "online-host-resume"]
+++

# Online play: review findings fixed

A review of the online-play code found gaps in the tests and in the handling of untrusted peers.
The fixes, all recorded in [the design](../../docs/design/online.md):

- **Protocol.** A guest now rejects a state that opens a seat once a move was made, or, after the
  start, opens a seat again or moves the guest's seat. A join that changes nothing is answered to
  the joiner only, so that one peer cannot make the host flood the others. The properties now
  check every rejection's reason, that a join or a leave changes only its peer's seat (a leave
  before the start gives the seat up), that seats keep their holders after the start, and that a
  peer is refused only when the game is full. Mutants that the old properties missed (a join
  taking a disconnected guest's seat, a leave in the lobby keeping the seat, the reasons checked
  in another order) now fail them.
- **Transport.** The host closes a connection that sends no hello within 10 s, one whose backlog
  passes 32 messages (its peer stopped reading), and one with more than 8 malformed frames; the
  guest gives up a connection after 8 too. The newest connection of a peer is decided by arrival,
  not by which handshake ends first. A guest's reconnection now says why (`Loss`), and it stops
  for good on a refused connection, a closed endpoint, or a version mismatch the host does not
  explain. New session tests cover each breach and each end.
- **Web UI.** A host opens each game with a fresh key, so guests of a game that is gone cannot
  take seats in the next one; a page that goes away closes its session. A failing network call or
  submission is shown as a fault instead of escaping as an unhandled rejection; a failure to open
  a game gives way to the next hot-seat game. After a reconnection, a guest's seat takes no pick
  until the host's next state.

Left open for the owner: whether the host may free a seat ([online-seat-control](../items/online-seat-control.md)).
Resuming a host after a reload ([online-host-resume](../items/online-host-resume.md)) now also
has to keep the game's own key.
