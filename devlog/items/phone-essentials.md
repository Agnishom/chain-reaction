+++
title = "Phone essentials: no lost games, tap targets, safe areas, Share"
kind = "feature"
status = "done"
depends_on = ["pwa-shell"]
+++

# Phone essentials: no lost games, tap targets, safe areas, Share

Keep a game in progress and offer it back on reopening (pull-to-refresh, the back gesture and a killed app lose it today), 44 px tap targets, what only tooltips and hover show made visible on touch, safe areas, no iOS input zoom, and a Share button for the join link. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).

Decided on 2026-12-24: games in progress are saved. This item saves hot-seat and computer games
in `localStorage` and offers to resume them; online games follow in `online-mobile`
([online-resume](../../docs/design/online-resume.md)).

**Done (2026-12-25)** ([entry](../entries/2026-12-25-phone-essentials.md)), in five commits; the
phone checks are in [pwa-device-check](pwa-device-check.md).
