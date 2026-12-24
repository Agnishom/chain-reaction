+++
title = "Installable and offline: manifest, icons, service worker"
kind = "feature"
status = "open"
depends_on = ["wasm-split"]
+++

# Installable and offline: manifest, icons, service worker

A manifest (with an explicit `id`), icons drawn from the game's chips, a hand-written service worker precaching the page, the worker chunks and the core module, and updates that never reload a game in progress. Hot-seat, computer and analysis then work offline. Waits on the owner's icon design and splash colour. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).
