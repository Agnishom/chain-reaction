+++
title = "Reaction preview: built"
date = 2026-12-24
tags = ["web"]
items = ["reaction-preview"]
+++

A click whose reaction fires any cell other than the clicked one now first plays it faded, with
round Explode and Cancel buttons over the board beside the cell. The move reaches its seat only
on Explode, so the computer's and remote moves never preview and nothing is sent online before
it. A new binding, `Game.preview(vertex)`, returns exactly what `play` would without changing the
game; a Rust property checks that against playing the same vertex on a replayed copy. The option
*Preview reactions* sits under Advanced, on by default.

One builder, one UI reviewer and a fix stage. The review found five issues, all fixed: a preview
could not be skipped (Skip now jumps to its held final board); on short boards the buttons
covered the clicked cell (they now try below, above, right, then left); holding Enter previewed
and then made the move; a screen reader could not tell the preview from the game (the board and
cells now say "preview"); and the architecture document's list of focus moves was incomplete.

Checked in headless Chrome on 3×3 and 2×12 boards, at 360 px and 900 px, light and dark. Not yet
tried in the browser: online play, against the computer, hexagonal boards, and an endless
reaction's preview.
