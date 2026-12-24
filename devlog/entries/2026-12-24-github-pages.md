+++
title = "GitHub Pages, and the remote's older history in old/"
date = 2026-12-24
tags = ["decision", "web", "build"]
items = ["deploy-web"]
+++

The owner asked to merge the remote, keeping its older code in `old/`, and for a branch that
GitHub Pages can serve directly.

- **The remote.** `origin/master` holds the project's earlier life, a Python/Pygame game with a
  minimax AI, already moved under `old/` there. Its history is unrelated to ours, so the merge
  (branch `merge-old`) only adds `old/`. The offline Markdown link check skips `old/`, which is
  kept as it was. `merge-old` joins `main` once the analysis work in the working tree is
  committed.
- **Serving from a subpath.** A project site lives at `/chain-reaction/`, where the build's
  root-relative asset URLs broke the page. Vite now emits relative ones (`base: "./"`). Served
  locally under `/chain-reaction/`, the page, the WebAssembly and the computer's worker loaded
  from there and the computer answered a move.
- **`gh-pages`.** An orphan branch holding only the output of `nix build .#web` and a
  `.nojekyll`, built from `merge-old`. Rebuilt by hand for now.
