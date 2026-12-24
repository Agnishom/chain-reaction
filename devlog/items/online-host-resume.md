+++
title = "Resume a hosted game after a reload"
kind = "task"
status = "dropped"
depends_on = ["play-online"]
+++

# Resume a hosted game after a reload

The host keeps its seats (with the guests' endpoint ids), the record and the game's own key in
`sessionStorage`. On a reload it resumes as the same endpoint, so the link still works and the
guests reconnect. Each hosted game has a fresh key (not the tab's), so that guests of a game that
is gone cannot take seats in the next one; the key kept must be that game's. See
[docs/design/online.md](../../docs/design/online.md).

Dropped on 2026-12-24: absorbed by [online-mobile](online-mobile.md), which resumes the host from
`localStorage` (an installed app's relaunch loses `sessionStorage`) as part of saving every
player's game ([online-resume](../../docs/design/online-resume.md)).
