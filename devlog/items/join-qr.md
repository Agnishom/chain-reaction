+++
title = "A QR code for the join link"
kind = "feature"
status = "active"
depends_on = ["play-online"]
+++

# A QR code for the join link

A button beside *copy* in the invitation shows the join link as a QR code, so a guest in the same
room can join with a phone camera. Design:
[online](../../docs/design/online.md#qr-code-for-the-join-link-2026-12-24).

**Built (2026-12-24):** on branch `worktree-agent-ae9fc2225c4edef64`, commit `d743134` (`qrcode` 0.15). Both screenshots decode with zbar to the exact join link. To be merged once `reaction-preview` is committed, since both touch the invitation's neighbours, `engine.ts`, `icons.ts` and `docs/architecture.md`.
