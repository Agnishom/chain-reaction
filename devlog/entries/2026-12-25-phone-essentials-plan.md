+++
title = "Phone essentials: the plan and the owner's decisions"
date = 2026-12-25
tags = ["web", "mobile", "decision"]
items = ["phone-essentials"]
+++

`phone-essentials` was planned by a workflow: four readers of the code (saved games, tap targets
and hover, the page's frame and Share, the project's conventions), three competing designs
(type-driven, minimal, player-first), two judges and a critic. It lands in five commits: saved
games, the page's frame (safe areas, no pull-to-refresh, no zoom on focus), 44 px tap targets,
touch visibility, and Share.

The owner's decisions are in [mobile-pwa](../../docs/design/mobile-pwa.md#phone-essentials-decided-2026-12-25).
They depart from the plan's recommendations in five places:

- reopening goes straight back into the game, instead of the start screen offering it;
- a finished game is offered as its review, not its game-over screen;
- a save that cannot be restored is reported, not passed over in silence;
- a second tab opening on the saved game is warned;
- a change of rules is not guarded by a version in the save.

Straight back in and updates from the start screen only meet in one place: an update reloads
from the start screen, which must not throw the player back into the game. So the save also
records whether the player was in the game when the page went away.
