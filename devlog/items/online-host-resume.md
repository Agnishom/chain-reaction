+++
title = "Resume a hosted game after a reload"
kind = "task"
status = "open"
depends_on = ["play-online"]
+++

# Resume a hosted game after a reload

The host keeps its seats (with the guests' endpoint ids), the record and the game's own key in
`sessionStorage`. On a reload it resumes as the same endpoint, so the link still works and the
guests reconnect. Each hosted game has a fresh key (not the tab's), so that guests of a game that
is gone cannot take seats in the next one; the key kept must be that game's. See
[docs/design/online.md](../../docs/design/online.md).
