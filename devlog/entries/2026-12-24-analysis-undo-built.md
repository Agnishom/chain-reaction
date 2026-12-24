+++
title = "Undo in analysis mode"
date = 2026-12-24
tags = ["web", "analysis"]
items = ["analysis-undo"]
+++

Built as the [design note](../../docs/design/analysis-mode.md) says (the *Undo* bullet), with the
calls it records under *As built*. In analysis mode the toolbar has an Undo button (an arrow
turning back, "Undo your last move"), and Ctrl+Z or Cmd+Z does the same, once per press. One undo
takes back your last move and every reply after it, so you are to move again; it repeats back to
your first turn, where the button is disabled. There is no redo.

How it works: the match now keeps, beside its history, the player who made each move, as the
engine reported it, and `undoneLength(movers, you)` (`web/src/lib/undo.ts`) is the number of moves
before your last one. App.svelte cancels a preview, skips the animation in progress, and calls
`play.rewind`, which cancels the computer's move if it is thinking (`computer.cancel()` terminates
a worker with a request in flight; an idle one is kept) and restarts the match with the moves left,
replayed through the engine without animation: the board is exactly the earlier position, and a
finished game is open again. The mode stays, and with it the seed and the analysis. The analyst
keeps the tree of each position it moved on from; when the position after the undo is shown, it
takes that tree back (`revisit` in `analysis-tree.ts`), its contents faded as from an earlier
study until the new study replaces them, with what was expanded kept, and the panel zooms back out
to it. Setups are compared by value there, since the rebuilt game's setup is a fresh object.

Tests: `undo.test.ts` plays random games on the real engine. After an undo you are to move, never
the computer; the same moves made again give the same game, through the engine and through the
match rebuilt with `newGame`; repeated undos stop at each of your turns back to your first, and no
further. Also tested: the analyst taking a kept tree back and starting afresh for one it no longer
has, `revisit` (a property over random trees), `computer.cancel`, `play.rewind` (only against the
computer, the mode kept), and the keys.

Checked in headless Chrome on 5×5 and 9×6 boards, playing first and (5×5) second: Undo disabled
before your first move; the button, Ctrl+Z and Cmd+Z each go back a turn, to the exact board
before your move; the first frame after an undo already shows the kept tree's cards (faded), and
the study then deepens it; Ctrl+Z at the start does nothing. Undo while the computer was thinking
went back at once, the cancelled search never played a move, and the computer answered the next
move normally (in about 0.8 s). Undo pressed 30 ms into your own move's animation went back to the
board before it. Each game was then played to its end (one of them by an endless reaction): Undo
removed the banner, reopened the game on the board before your last move, with the panel's tree,
and play went on. No errors in the console.

A review then found three things, all fixed. A screen reader heard nothing on an undo, since the
live region said whose turn it was before and after; it now says how many moves went back and
the move to be made next ("Took back 2 moves, back to move 3. Vermilion circle to move."), until
the game moves on, so that each undo in a row is heard (`undoneAnnouncement`; a property checks
that the announcements of undos in a row differ). Ctrl+Z did nothing on a Cyrillic or Greek
layout, whose key there is "я" or "ζ"; when the key is not ASCII, the key where a US layout has Z
(`code` `KeyZ`) now counts, while on Latin layouts the layout's own Z still wins (AZERTY, Dvorak),
checked by properties over every code point. And the docs: the architecture now lists the focus
moved to the board by an undo that disables the button, and the design note records that undo
stops at your first turn, so that when you play second the computer's opening move stays.
Checked in headless Chrome (5×5, playing first and second): two undos in a row from the Undo
button, each announced (a MutationObserver saw both texts), the focus on the board after the
second, which disabled the button; Ctrl+"я" with `code` KeyZ took a turn back.
