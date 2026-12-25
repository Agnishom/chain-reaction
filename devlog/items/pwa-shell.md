+++
title = "Installable and offline: manifest, icons, service worker"
kind = "feature"
status = "done"
depends_on = ["wasm-split"]
+++

# Installable and offline: manifest, icons, service worker

A manifest (with an explicit `id`), icons drawn from the game's chips, a hand-written service worker precaching the page, the worker chunks and the core module, and updates that never reload a game in progress. Hot-seat, computer and analysis then work offline. The icon (`web/icons/icon.svg`, adapted from Lorc's Bubbles, CC BY 3.0) and the splash colour (`#161618`) are decided. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).

**Done (2026-12-25)** ([entry](../entries/2026-12-25-pwa-shell.md)). The phone checks are
[pwa-device-check](pwa-device-check.md).
