+++
title = "A QR code for the join link"
kind = "feature"
status = "done"
depends_on = ["play-online"]
+++

# A QR code for the join link

A button beside *copy* in the invitation shows the join link as a QR code, so a guest in the same
room can join with a phone camera. Design:
[online](../../docs/design/online.md#qr-code-for-the-join-link-2026-12-24).

**Done (2026-12-24):** a QR button beside *copy* in the invitation; the code is computed by the `qrcode` crate (0.15) in the wasm crate and drawn as an SVG, black on white in both themes. Built on a branch and merged; the agent's light and dark screenshots both decode with zbar to the exact join link. The show/hide toggle is unit-tested as two rendered states, not as a click (no jsdom); the click was checked in headless Chrome.
