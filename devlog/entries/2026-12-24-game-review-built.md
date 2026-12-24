+++
title = "Analysing a finished game: the review"
date = 2026-12-24
tags = ["web", "analysis"]
items = ["game-review"]
+++

Built as the [design note](../../docs/design/analysis-mode.md) says (*Analysing a finished game*),
with the calls it records under *As built*. The game-over banner has an *Analyse* button in every
mode (hot-seat, against the computer, analysis, online). It opens the review: the analysis mode's
screen over the game just played. The board shows the position before the move selected, with its
coordinates and the analysis's hints, the move played marked by a dashed ring and the mover's
ghost chip; the panel shows the analysis of that position from the point of view of the player who
was to move. Step buttons, ←/→ and Home/End go through the game, from the first move to the end,
where the panel gives way to a summary of each player's moves and their worst three. Above the
board, the move played and its rating ("best", "−5 chips", "missed a win in 3") with the best move's
cell, and a chart of the advantage, one column per position, which a click jumps through; the chart
is also the review's slider for the keyboard and screen readers, whose value text says the move
and its rating in words, as does a live region.

How it works: opening the review is a change of mode (`play.review`), so an online session is left
then and nothing more is sent, and the computer stops; from hot-seat play or a game against the
computer, *Back to the game* returns to the finished game, which the match still holds. The review
replays the game once through the engine (`replay`) for its boards, uses an analyst of its own for
the panel, and a rater (`rater.svelte.ts`), in a worker of its own, which studies each position for
its mover for the analysis's second, one at a time, the move selected first: each step judges the
move played against the best of the same ranking (`judged` in `review.ts`), so both are valued at
the same depth, and the rating shows from the first step and settles when the study stops. The
chart turns each position's value (its best score for its mover) into a tug of war between two
players, up for you, or, with more players, into the advantage of the player to move.

Tests: `review.test.ts` (properties over made-up scores and rankings: the preference order, a move
best exactly when it scores as the best, the words consistent with both scores, the order of the
ratings rating each position once whatever is selected, stepping within the game, the keys, the
chart's columns and its mirror for the other player, the summary), `rater.test.ts` (against fake
workers), `replay.test.ts` (random games on the real engine: the boards replayed, and a real study
of every position ranking the move played, its best move rated best), and the review mode in
`play.test.ts`.

Checked in headless Chrome against a dev server: a 3×3 hot-seat game (14 moves, ended by an endless
reaction), a 5×5 game against the computer (36 moves) and a 3×3 game in the analysis mode, each
played to its end, then reviewed. The review opened with the focus on the chart, on move 1; ←, →,
Home, End and the step buttons moved through the game, and the arrows on the board kept to the
board; the board marked the move played and named it ("…, the move played"); the panel took the
point of view of each mover in turn and had no Play buttons; the ratings filled the chart in the
background, the move selected first, and a click on the chart went to its column. The live region
and the slider's value text said, for instance, "Move 21 of 36: Vermilion circle played a4, gave
away ½ chip; best was a3." At 360 px wide (light and dark) nothing
overflowed. Back to the game showed the banner again with the focus on New game, and New game from
a review of the analysis mode started a new game in it, with its panel. A three-player game drew each column in its mover's
colour. Online, a host and a guest tab played a 3×3 game through the public relays and each opened
the review: the relay's socket closed within 100 ms, and while reviewing neither tab sent a frame
other than the dev server's own `{"type":"ping"}`. No errors in the console.

**After a review of the change.** A reviewer found five things; four are dealt with here.
- *The board on a phone.* At 360 × 740 a 6 × 6 board in the review was 117 px high (the analysis
  mode's is about 290 px), and 69 px at the end, where the summary's fixed 45dvh pushed its
  coordinates out of the frame: the "nothing overflowed" above held for the width only. On a narrow
  screen the board's stage now keeps at least 30% of the height and the panel gives way down to
  that; the moves' card is compact there (the chart 40 px high, not 52, smaller gaps); the summary
  takes what it needs, up to 45dvh, and scrolls (positioned, so that its hidden words no longer
  stretched the page). Measured in headless Chrome on a 6 × 6 hot-seat game of 68 moves: at
  360 × 740 the board is 222 px at the first move and at the end, the panel 272 px while the moves
  are rated (292 px after), its tree's 12rem inside it, and the page does not scroll; at 390 × 844,
  253 px (334 px at the end); at 1280 × 800, 498 px as before.
- *The focus.* A step button disabled by its own step (First move, The end, or Previous and Next at
  the ends) and a summary entry (gone with the summary once its move is selected) dropped the focus
  to the page. The chart now takes it (`keepFocus`); checked by activating each button in Chrome,
  and the step buttons that stay enabled keep it.
- *Moves that will not be rated.* A move whose rating failed was said to be "not yet rated", and,
  after a failure of the worker, the moves it never reached kept a spinner for good. Where a
  move's rating stands is now `standingOf` (rated, pending, or unrated): such moves show a warning
  ("It was not rated.", or the reason) and are said to be "not rated". Tested in `rater.test.ts`
  (a test that fails with the old rule) and `review.test.ts`.
- *The docs on the keys.* docs/architecture.md said the board and the tree keep their keys by
  `preventDefault`; the review in fact ignores a key whose target is anywhere in the analysis panel,
  the board or the tree (by selector) as well. The docs now say so.

Not done here: the live region and the slider's value text change at each step of the selected
move's study (in Chrome, three times within a second for one move, a provisional "the best move"
among them), and a summary entry says its rating twice ("−2½ chips (gave away 2½ chips)").
