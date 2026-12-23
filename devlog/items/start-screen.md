+++
title = "A start screen that decides the mode"
kind = "feature"
status = "done"
depends_on = ["play-online"]
+++

# A start screen that decides the mode

As decided in [the entry](../entries/2026-12-23-start-screen.md): setup plus *Play here* and
*Host online*; online is one player per device; a URL setup prefills; a join link skips it; a
home button returns to it.

**Done (2026-12-23).** Built by a workflow (one builder, two reviewers, nine findings fixed); the
URL change I made myself: the setup is kept in `localStorage` (`web/src/lib/kept-setup.ts`).
Checked in Chrome: a query in the URL is ignored and dropped, choices survive a reload, *Host
online* shows the lobby inline and the page's URL stays bare, a guest's URL holds only the
ticket, moves pass both ways, and *Home* on the guest returns to the start screen while the host
shows it disconnected.
