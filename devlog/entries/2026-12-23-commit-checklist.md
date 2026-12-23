+++
title = "A commit checklist, enforced by a hook"
date = 2026-12-23
tags = ["process", "decisions"]
items = ["commit-checklists", "docs-architecture", "docs-algorithm"]
+++

# A commit checklist, enforced by a hook

The owner asked for the architecture and algorithm documents to be kept current, written into the
preamble, and for a checklist that makes forgetting them hard. The preamble now says both (the
owner approved the exact wording).

- `.githooks/checklist` holds the items, one per line: an id and a question. It starts with
  three: `architecture-doc`, `algorithm-doc`, and `rules` (the preamble's own example: a rules
  change updates the Lean theory, the engine, the explainers and the devlog).
- `.githooks/commit-msg` refuses a commit whose message lacks `Checked-<id>: checked` for an item
  in its last paragraph, and prints the missing items with their questions. The answer is
  trusted; the hook only makes sure it is given.
- The dev shell sets `core.hooksPath` to `.githooks`. `nix flake check` runs the hook on messages
  that answer everything, miss an item, or answer outside the last paragraph (`commit-checklist`),
  and shellcheck covers it.

Worktrees of older commits have no `.githooks`, so the hook does not apply there.
