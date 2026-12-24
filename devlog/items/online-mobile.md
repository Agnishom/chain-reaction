+++
title = "Online play on phones: surviving the background"
kind = "feature"
status = "open"
depends_on = ["pwa-shell"]
+++

# Online play on phones: surviving the background

A backgrounded host stalls everyone and a killed one loses the game with guests retrying forever; the host may end the game on an app switch (pagehide); seat recovery does not survive an installed app's relaunch; a wake lock would keep the screen on. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).
