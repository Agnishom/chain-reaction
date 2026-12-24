+++
title = "Analysis mode: decisions"
date = 2026-12-24
tags = ["decision", "web", "algorithm"]
items = ["analysis-mode", "analysis-undo", "game-review"]
+++

The owner asked for an analysis mode: play against the computer while the game tree is shown
beside the board, explorable, with the game as the main focus. Asked one question at a time, the
owner chose: each position lists its best few moves with their scores, and other moves can be
opened by clicking; the panel opens two levels deep and expands on click; zooming in focuses a
node, with a breadcrumb trail back. Exploring never changes the game. The lead's calls are in
[the design note](../../docs/design/analysis-mode.md).

After seeing the first build, the owner found it sterile and not gamelike, and chose a redesign:
the best moves glow on the real board, and the panel becomes move cards drawn with the game's own
chips, a tug-of-war bar for the outcome and what each move does, in place of coordinates and bare
numbers ([design](../../docs/design/analysis-mode.md#a-gamelike-look-2026-12-24)).

The owner then asked for cell coordinates on the board (the analysis names cells such as "e3"),
a fluid two-way link between board and panel, the panel zooming with the game instead of
reloading after a move, and undo in analysis mode; the first three were added to the redesign,
and undo is queued after it as [analysis-undo](../items/analysis-undo.md).

The owner also asked to analyse any finished game, whatever the mode; queued as
[game-review](../items/game-review.md).

