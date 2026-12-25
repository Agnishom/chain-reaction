+++
title = "Continuous integration"
kind = "task"
status = "active"
depends_on = []
+++

# Continuous integration

GitHub Actions ([.github/workflows/ci.yml](../../.github/workflows/ci.yml)): every check of the
flake but the Lean theory on pushes to `main` and pull requests, and the web app built and deployed to GitHub Pages from `main`.
Only nixpkgs' public cache, as the owner asked
([entry](../entries/2026-12-24-ci.md)).

**Waiting (2026-12-25):** the first runs failed on Linux only, in `markdown-links`: lychee found no
CA certificates in the sandbox. Fixed on 2026-12-25 by pointing `SSL_CERT_FILE` at nixpkgs'
`cacert`. The checks after it in the same `nix build` had not run yet, so they are untested on
Linux. To finish (the owner does it): push, set Settings → Pages → Source to "GitHub Actions",
watch the run, then retire the `gh-pages` branch.
