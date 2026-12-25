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
   switch: a guest drops its seat, a host ends the game for everyone. The Invite's Share button
   (`phone-essentials`) makes this likelier for a host: on iOS, an app picked in the share sheet
   may take the screen and fire `pagehide` in the middle of the lobby (unconfirmed).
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

## As built: local games

Built in `phone-essentials` (2026-12-25), with the owner's decisions of
[mobile-pwa.md](mobile-pwa.md#phone-essentials-decided-2026-12-25); how it works is in
[architecture](../architecture.md#saved-games).

- **One saved game**, in `localStorage` under `chain-reaction.game`: the last hot-seat game or
  game against the computer in which a player here made a move. `chain-reaction.online-game`
  stays reserved for the online game of `online-mobile`, so that a local save and an online one
  never replace each other.
- **The format** [ref:saved-game-format] is JSON with its keys in a fixed order: `version` (1),
  `game` (the game's id, 64 random bits in hex), `kind` (`hotSeat` or `computer`), against the
  computer `seed`, `you` and `display` (`game` or `analysis`), then `setup` (the start screen's
  text of the setup), `moves`, `left` and `savedAt`. It has the `{setup, moves}` of the network's
  game record, so the online save can share its parse.
- **The parse is strict**: a text is taken whole or not at all. Each field's type is checked, the
  record written again must be exactly the text (so nothing was defaulted, clamped or added), the
  save must be younger than 7 days (§5; an expired save is passed over in silence), and the engine
  must replay the moves. A save that fails otherwise is reported in one line on the start screen.
  No version of the rules is recorded: the owner accepts that an old save replays under new rules.
- **Replaced only at a first move made here**: a new game never writes until a player here moves
  in it (against the computer, until you move, so not when the computer moves first), so Home, New
  game or Again by mistake loses nothing; the save is never cleared, only replaced or expired. The
  game saved is saved after every move and every undo, back to no move (the owner's decision: an
  undo is saved too).
- **Left or not**: the save records whether the player left the game (for the start screen or
  another game), and each tab records in `sessionStorage` (`chain-reaction.shown`) the local game it
  shows, or none. A reload keeps that record, so a reloaded tab goes straight back into the saved
  game only if it showed it; a new session (a new tab, a killed app) has none, and goes back in if
  the player had not left the game. A tab showing the game confirms it, not left, as it is hidden
  or unloaded, in case another tab that left it marked it. Otherwise the start screen offers it
  (§3's *Resume game*, or *Last game*, its review, once it is over). So an update, which reloads
  only from the start screen, never throws the player into a game, even one another tab plays.
- **Last writer wins** between tabs: each tab writes at its own moves, and the start screen reads
  the save afresh, also when another tab writes it. Marking a game left keeps the time of its last
  save, so it never outranks a later save by another tab. A tab that opens the saved game while
  another plays it says so in one line, over a `BroadcastChannel` asked by the game's id, the
  answers addressed to the tab that asked. A page also keeps its last save in memory, so Home, then
  Resume works where storage is blocked; storage that refuses a save is reported once.
