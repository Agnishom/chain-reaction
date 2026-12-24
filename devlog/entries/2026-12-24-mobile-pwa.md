+++
title = "The web app on phones: what a PWA would take"
date = 2026-12-24
tags = ["web", "mobile", "research"]
items = ["pwa-shell", "phone-essentials", "phone-layouts", "online-mobile"]
+++

The owner asked what it would take for the app to work as a progressive web app on phones. A
read-only research workflow (four investigators: installability, the UI on touch, running on a
phone, platform facts; then a fact-checker over 41 of their claims, of which 33 held, 2 were
corrected and 6 stayed unconfirmed) found that the app has none of a PWA's pieces yet, that the
engine side suits phones, and that the work falls into four items, now queued after
`game-review`: installable and offline (M), phone essentials (M), layouts (M), and online play
surviving the background (L). Findings, sources and the owner's open decisions are in
[mobile-pwa](../../docs/design/mobile-pwa.md).

The fact-checker's two corrections: the manifest's `id` resolves against the origin, not the
manifest's URL, so it must be set to `/chain-reaction/` explicitly on a shared domain; and Safari
copying cookies into a newly added web app applies to Mac web apps, not iOS (on iOS the storage is
simply separate).
