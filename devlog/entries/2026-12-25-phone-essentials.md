+++
title = "Phone essentials done: saved games, the phone frame, tap targets, touch, Share"
date = 2026-12-25
tags = ["web", "mobile"]
items = ["phone-essentials", "pwa-device-check", "phone-layouts"]
+++

`phone-essentials` is done, in five commits after the plan
([entry](2026-12-25-phone-essentials-plan.md)). The owner was away for the last three, and had
agreed to them beforehand. As built:
[mobile-pwa](../../docs/design/mobile-pwa.md#phone-essentials-as-built-2026-12-25).

1. **Saved games** (`9268e68`, [entry](2026-12-25-saved-games.md)).
2. **The phone frame** (`485fc8e`): safe areas, no pull-to-refresh, 16px fields.
3. **Tap targets** (`4a6c0e3`): 44px everywhere, toolbar look kept.
   - Review confirmed 2 findings: the breadcrumbs grew the panel on touch; the credits' link was
     too small.
4. **Touch** (`00d327e`): hover looks only with hover, the analysis strip, three facts as text.
   - Review confirmed 3 findings: the strip did not name the mover to screen readers; two wrong
     doc claims.
5. **Share** (this commit): a Share button for the join link, and a person-with-a-plus icon for
   the toolbar's Invite.
   - Review confirmed 2 findings: the fallback copy was silent to screen readers; a hover border
     stuck after a tap.

**Two flaky property tests,** found by runs of `nix flake check` along the way, fixed in commits
of their own:

- **A late presence answer** could re-show a dismissed notice (`bb22167`). This was a real bug,
  not yet reachable from the UI.
- **The tree's reveal property** ignored the half pixel that `revealing` deliberately does not
  move (`c83afcd`). This was a test bug.

**Two choices made while the owner was away, each one line to reverse:**

- **The analysis strip shows on every device,** not only on touch, since keyboard users cannot
  see tooltips either. On a desktop it takes 54–74px from the tree's canvas.
- **A tapped tree card keeps its cell hinted** on the board while it has the focus. This is the
  touch form of hovering, and it matches the card the strip shows.

**Not checked:**

- a device without hover, since this Chrome always matches `(hover: hover)`;
- the Share sheet and the toolbar's Invite in a live online game, since hosting would use the
  public relays, which no test here touches;
- a screen reader;
- anything on a phone. The phone cases are now in `pwa-device-check`.
