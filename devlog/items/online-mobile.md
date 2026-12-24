+++
title = "Online play on phones: surviving the background"
kind = "feature"
status = "open"
depends_on = ["pwa-shell"]
+++

# Online play on phones: surviving the background

A backgrounded host stalls everyone and a killed one loses the game with guests retrying forever; the host may end the game on an app switch (pagehide); seat recovery does not survive an installed app's relaunch; a wake lock would keep the screen on. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).

Design agreed on 2026-12-24 ([online-resume](../../docs/design/online-resume.md)): every device
saves its game in `localStorage` (the host before it sends each move), an app switch is a pause
(only *Leave game* closes a session), a killed host or guest resumes with its saved key, and
`Join` carries the game's id, its length and a hash (protocol version 3). Absorbs
`online-host-resume`.
