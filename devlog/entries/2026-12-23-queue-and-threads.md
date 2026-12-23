+++
title = "The owner's queue, and tracking parallel threads"
date = 2026-12-23
tags = ["devlog", "decisions"]
items = ["literature-survey", "compare-end-rules", "engine-rules", "board-ui", "play-hotseat"]
+++

# The owner's queue, and tracking parallel threads

The owner asked that work started in parallel (such as the literature survey) be tracked
explicitly, so that on returning it is easy to see what runs, what comes next and what needs
their attention, and so that reprioritising is easy.

- **Every thread is an item.** Work in progress is an item with status `active`, whose note says
  what runs and where its result will go: now the [literature survey](../plan.md#literature-survey).
- **The queue** (`devlog/queue.toml`) holds the owner's priorities as two ordered lists: `next`
  (what happens next) and `owner` (what waits for the owner: decisions, reviews). The generated
  plan shows them first, with what each item waits for. Reprioritising is reordering a list.
  `devlog-index` rejects a queued item that is unknown, done, dropped or listed twice, so the
  queue cannot go stale silently.
- **Current priorities** (from the owner): finish the survey, then hot-seat play (engine rules,
  board view, play), then [which end rule is most natural](../plan.md#compare-end-rules), now an
  item with the candidate rules and the criteria.
