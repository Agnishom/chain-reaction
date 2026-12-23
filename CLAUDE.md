Read [preamble.md](preamble.md) first: it holds the project's aims and principles. Use the
terminology of [docs/glossary.md](docs/glossary.md). The state of
the work is in [devlog/plan.md](devlog/plan.md) (planned and open items, and their dependencies)
and [devlog/index.md](devlog/index.md) (entries). The owner's priorities are in
[devlog/queue.toml](devlog/queue.toml): keep it current, and track every thread of work started
in parallel as an `active` item. Add a devlog entry for each meaningful chunk of
work, keep the items in `devlog/items/` up to date (status, dependencies), and
regenerate the index with `nix run .#devlog-index`.

The owner asked for two documents kept current with the code: `docs/architecture.md` (the web
app, from the engine to the UI) and `docs/algorithm.md` (the algorithm that plays the game).
Update them in the same commit as any change they describe, and check their claims against the
code, not against memory. Decisions and their reasons stay in the design notes in `docs/design/`.

Every commit message answers the checklist in `.githooks/checklist` with trailers in its last
paragraph (`Checked-<id>: checked`, next to `Co-Authored-By`); the `commit-msg` hook, enabled by
the dev shell, refuses a commit without them. Answer only after asking yourself the question.
