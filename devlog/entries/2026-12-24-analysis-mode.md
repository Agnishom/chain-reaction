+++
title = "Analysis mode: decisions"
date = 2026-12-24
tags = ["decision", "web", "algorithm"]
items = ["analysis-mode"]
+++

The owner asked for an analysis mode: play against the computer while the game tree is shown
beside the board, explorable, with the game as the main focus. Asked one question at a time, the
owner chose: each position lists its best few moves with their scores, and other moves can be
opened by clicking; the panel opens two levels deep and expands on click; zooming in focuses a
node, with a breadcrumb trail back. Exploring never changes the game. The lead's calls are in
[the design note](../../docs/design/analysis-mode.md).
