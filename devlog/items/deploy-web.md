+++
title = "Where is the web UI served from?"
kind = "question"
status = "open"
depends_on = ["play-online"]
+++

# Where is the web UI served from?

A join link only helps someone who can open the page, so for two computers the built UI must be
served somewhere they both reach (GitHub Pages, say). For the owner to decide. Until then, online
play can be tried in two tabs of one browser, or across a local network.

**Decided (2026-12-24):** GitHub Pages, from a `gh-pages` branch holding the built site
([entry](../entries/2026-12-24-github-pages.md)). Pushed on 2026-12-24 (and `main` replaced `master` as
the remote's default branch); it is served once Pages is pointed at it. It is rebuilt by hand for now.
