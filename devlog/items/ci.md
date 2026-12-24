+++
title = "Continuous integration"
kind = "task"
status = "active"
depends_on = []
+++

# Continuous integration

GitHub Actions ([.github/workflows/ci.yml](../../.github/workflows/ci.yml)): `nix flake check` on
pushes to `main` and pull requests, and the web app built and deployed to GitHub Pages from `main`.
Only nixpkgs' public cache, as the owner asked
([entry](../entries/2026-12-24-ci.md)).

**Waiting (2026-12-24):** committed, not yet pushed (the owner pushes). To finish: push, set
Settings → Pages → Source to "GitHub Actions", watch the first run (the Linux build has never run;
check the time it takes and the disk space of the `checks` job), then retire the `gh-pages` branch.
