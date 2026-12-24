+++
title = "Analyse a finished game"
kind = "feature"
status = "done"
depends_on = ["analysis-mode"]
+++

# Analyse a finished game

After any game (hot-seat, against the computer, online), *Analyse* on the game-over banner opens
the game in a review: step through the moves with the analysis tree at each position, each
played move rated against the best, and a chart of the advantage. Design:
[analysis-mode](../../docs/design/analysis-mode.md#analysing-a-finished-game-2026-12-24).

**Done (2026-12-24)** ([entry](../entries/2026-12-24-game-review-built.md)): *Analyse* on the
game-over banner, in every mode, opens the review: the board before each move with the move played
marked, the analysis panel for the player who was to move, stepped by buttons, ←/→, Home/End and a
click on the chart; every move rated in the background against the best of the same study ("best",
"−5 chips", "missed a win in 3"); a chart of the advantage; a summary of each player's worst moves
at the end. Online, opening the review leaves the session, and nothing more is sent.

**Left open:** the review cannot be opened again once left (from an online game, or after a new
game), and there is no way to share or save a game's record. On a phone the board keeps 30% of the
height, but below about 700 px of height the panel's tree no longer fits the panel, as in the
analysis mode: the phone layouts proper wait for [phone-layouts](phone-layouts.md). The review's
live region and the chart's value text change at each step of the selected move's study (a
provisional rating said, then taken back), and a summary entry says its rating twice.
