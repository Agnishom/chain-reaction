+++
title = "The plan as a dependency graph"
date = 2026-12-23
tags = ["process", "devlog"]
items = ["engine-rules", "mathlib"]
+++

# The plan as a dependency graph

The owner asked for plans, features, slices and open items to be linked explicitly in the devlog,
as a directed acyclic graph, so that they can be revisited across sessions.

- `devlog/open.md` is replaced by **items**: one note per unit of work in `devlog/items/`, with a
  kind (feature, slice, task, question, theorem), a status (open, active, done, dropped) and the
  items it depends on. Entries name the items they are about in their front matter.
- `tools/devlog` now also generates [plan.md](../plan.md): a Mermaid diagram of the graph, what is
  active, ready to start and blocked, and for each item its dependencies, dependents and log
  entries. It fails on unknown items, on cycles (property-tested), and when the generated files
  are stale.
- The preamble's devlog guideline describes this.

The items so far are the old open items, the four goals as features, the theorems from the
[decisions on the rules](2026-12-23-rules-decisions.md), and the tasks between them. The two
items that unblock the most are the [engine's rules](../plan.md#engine-rules) and
[Mathlib](../plan.md#mathlib).
