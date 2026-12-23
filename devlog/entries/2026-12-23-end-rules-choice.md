+++
title = "End rules on the start screen: decisions"
date = 2026-12-23
tags = ["rules", "web", "decisions"]
items = ["end-rules-choice", "compare-end-rules", "lean-end-rules"]
+++

# End rules on the start screen: decisions

The owner asked for a choice of end rules on the start screen, under *Advanced*:

- **Elimination** is the default, the classic rule. A player with no chips is out once they have
  made their first move.
- **Most chips** (the rule so far), **One owner**, **Fixed horizon** and **Misère** sit under
  *Advanced*. Some may go once the end-rule study has results.
- **One owner is for three or more players only.** A side agent noted that with two players it is
  the same game as Elimination, and the owner agreed.
- **Misère is for two players only.** I had first described it as "the mover is out and play goes
  on", which cannot work: an endless stabilization leaves no board to play on. The owner chose to
  offer it only for two players.

I asked to update the rules section of `preamble.md`, which describes only the Most chips rule, and
proposed exact wording. The owner said *not now*, so the preamble is unchanged and the decisions
live here and in [docs/design/end-rules.md](../../docs/design/end-rules.md).
