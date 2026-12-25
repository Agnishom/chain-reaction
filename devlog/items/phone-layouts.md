+++
title = "Layouts for phones: analysis in portrait, landscape"
kind = "feature"
status = "open"
depends_on = ["phone-essentials"]
+++

# Layouts for phones: analysis in portrait, landscape

Analysis mode in portrait shrinks cells to 28 px (17 px on an iPhone SE), and landscape is not designed for. Plan and findings: [mobile-pwa](../../docs/design/mobile-pwa.md).

Found by `phone-essentials`' tap targets (2026-12-25): in the review at 360×740, a focused
card's trail (one row of 44 px crumbs on touch) spills below the 264 px analysis panel, and at
320×700 the tree spills about 70 px below the panel while moves are rated (mostly there before;
the 44 px step row adds 8 px).
