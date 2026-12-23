+++
title = "The start screen is in"
date = 2026-12-23
tags = ["web", "progress"]
items = ["start-screen"]
+++

# The start screen is in

The page now opens on a start screen: players, rows and columns, with *Play here* and *Host
online*. Online is one player per device; the lobby shows the link and the seats, then folds into
an invite button once the game starts. *Home* returns to the start screen and leaves an online
game. The in-game setup popover is gone, so there is one place to choose a setup.

A workflow built it and two reviewers looked at the mode logic and the UI; the fixes cover a guest
leaving before the host's first state, focus when the lobby appears and goes, the page's
back/forward cache, and screen-reader announcements of joins. I then removed the setup from the
URL, as the owner decided: the start screen's choices are kept in `localStorage`.

Checked in Chrome through the public relays (see the [item](../items/start-screen.md)). The web
tests: 54 pass. Joining took about ten seconds this time, against three earlier; worth watching
in the [online review](../items/online-review.md).
