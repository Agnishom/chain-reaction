+++
title = "Saved games: hot-seat and computer games survive a reload, the back gesture and a killed app"
date = 2026-12-25
tags = ["web", "mobile"]
items = ["phone-essentials", "pwa-device-check"]
+++

The first of `phone-essentials`' five commits. How it works:
[architecture](../../docs/architecture.md) (*Saved games*), and the as-built section of
[online-resume](../../docs/design/online-resume.md).

**What it does:**

- Hot-seat and computer games are saved in `localStorage` after every move and every undo.
- **The save is replaced** once a player at this device moves in the next game. The computer
  moving first in a game started by mistake replaces nothing.
- **Reopening goes straight back into an unfinished game** the tab showed when it went away.
  - Each tab records the game it shows in `sessionStorage`, which a reload keeps.
  - A killed app has no such record, so it relies on the save's `left` flag. A tab marks the save
    not left when it is hidden while showing the game.
- **The start screen offers the saved game:** "Resume game", or "Last game", which opens a
  finished game's review.
- **Notices:** a save that cannot be read, or storage that refuses writes, is reported in one line.
- **Two tabs:** a tab that opens the game while another tab shows it says so, through a
  `BroadcastChannel`, with messages addressed to the tab that asked.

**How it was built:** a workflow of one implementer, then two review rounds. Each round had three
reviewers, an adversarial verifier per reviewer, and a fixer.

- The first round confirmed 13 findings. Among them:
  - a tab on the start screen could reload into a game it never showed;
  - leaving a game restamped its save, so it beat a newer save from another tab;
  - with three tabs, a tab could be told of another's opening;
  - Resume took the focus when another tab saved;
  - the mode was shown only by an icon that screen readers skip.
- The second round confirmed 6:
  - the computer's first move replaced the save;
  - the start screen's notice was never announced, because its live region appeared already
    holding it;
  - a dismiss dropped the focus;
  - two duplicated notions of "the game shown" were merged into one.
- Each logic fix came with a property test that fails on the old code. One example is a model of
  two tabs sharing a storage that may refuse writes.

**Checked in Chrome** against the dev server. Each case passed:

- A hot-seat game reloaded mid-turn comes back with the same board and player.
- Home, then reload, lands on the start screen, with Resume focused. Resume reopens the same game.
- A computer game started by mistake, where the computer moved first, left the hot-seat save in
  place.
- A computer game reloaded while the computer was thinking reopens, and the computer moves.
- Analysis display: reopens on the current position, with no console errors.
- A corrupted save: the notice appears, and nothing is offered. Dismissing it gives the focus to
  the first choice.
- A second tab opens straight into the game with "This game is open in another tab."
- A finished game reloads onto the start screen, and "Last game" opens its review.
- Storage that refuses writes: the notice appears, and Home then Resume still works within the
  page.

**Not checked:** a screen reader announcing the notices, the dark theme, and anything on a phone.
The phone cases are added to `pwa-device-check`.
