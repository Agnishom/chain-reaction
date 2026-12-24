# Saving and resuming games, online play surviving the background: design

Agreed with the owner on 2026-12-24 ([entry](../../devlog/entries/2026-12-24-online-resume.md)).
The owner asked that games in progress be saved on phones, and that all players save progress
locally, with a protocol for restoring a game. The plan for phones is in
[mobile-pwa.md](mobile-pwa.md); the online design in [online.md](online.md).

## What already works

- The host sends the whole record after every change, and every peer checks it by replaying it
  in its engine, so a guest that missed messages catches up from the next one.
- A guest whose connection drops reconnects (backoff 1, 2, 4, then 8 s), joins again and reclaims
  its seat by its endpoint id; after the start, the host keeps the seat, marked disconnected.

## What fails on a phone

1. The page closes its session on `pagehide` (`web/src/main.ts`), which iOS may fire on an app
   switch: a guest drops its seat, a host ends the game for everyone.
2. The game lives only in the host's memory: a killed host loses it, and guests retry forever
   without explanation.
3. Keys are in `sessionStorage` (guests) or memory (hosts), which an installed app's relaunch loses.

## The design

1. **Every device saves its game** in `localStorage`, which survives a relaunch: one saved online
   game, keyed by the host's endpoint id, with its role and seat, its secret key for this game,
   the host's ticket, the setup and the moves. The host also saves the seats with the guests'
   endpoint ids. **The host saves each move before it sends it**, so its saved record is never
   behind a guest's, and its record stays the authority without any merging. Hot-seat and
   computer games are saved the same way, without the network's parts.
2. **A short app switch is a pause, not a departure.**
   - Only the explicit *Leave game* closes a session; `pagehide` and `visibilitychange` no longer
     do. A page that is really gone is noticed by the connection's idle timeout (about 30 s), and
     its seat is shown as away.
   - When the page is shown again, a guest reconnects at once instead of waiting for its backoff;
     the host's next record brings it up to date.
   - The other players see the seat as away ("Vermilion is away"); on that player's turn the game
     waits. Nothing is forfeited automatically.
   - A screen wake lock during online games (Home Screen apps since iOS 18.4) keeps phones from
     sleeping mid-game.
3. **A killed app resumes from its save.**
   - On relaunch the start screen offers *Resume game* (a join link, if there is one, still goes
     straight to joining).
   - A guest reopens its endpoint with the saved key and dials the saved ticket; `Join` reclaims
     its seat as today.
   - A host reopens its endpoint with the saved key, so its endpoint id and link are unchanged,
     and rebuilds its state by replaying the saved moves through the engine; the guests' backoff
     loops find it again within about 8 s. This absorbs `online-host-resume`, with
     `localStorage` in place of `sessionStorage`.
4. **A restore handshake** (protocol version 3).
   - `Join` also carries the game's id (the host's endpoint id), the number of moves the guest
     knows and a hash of its record.
   - The host checks that the guest's moves are a prefix of its own: if so, the guest is merely
     behind and the next record catches it up; if not (a corrupted save), the host's record wins
     and the guest is told so.
   - A guest that has not reached its host for 2 minutes stops retrying silently and says "The host
     is away", offering *Keep waiting* or *Leave*.
5. **Saved games are tidied.** A finished game is kept for *Analyse*; a save expires after 7 days.
   Keys never leave the device.

## Decided with the owner

- **A host that never comes back** (storage cleared, phone lost): guests keep their copy to
  analyse it or to finish it against the computer. A guest does not re-host from its copy: without
  signed moves, it could forge the other players' moves.
- **No automatic forfeits.** Freeing an away player's seat stays with `online-seat-control`.
- **Order:** saving local games (hot-seat, computer) comes first, in `phone-essentials`; saving
  and resuming online games, the `pagehide` change, the handshake and the wake lock are
  `online-mobile`, after `pwa-shell`.
