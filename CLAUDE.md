Read [preamble.md](preamble.md) first: it holds the project's aims and principles. Use the
terminology of [docs/glossary.md](docs/glossary.md). The state of
the work is in [devlog/plan.md](devlog/plan.md) (planned and open items, and their dependencies)
and [devlog/index.md](devlog/index.md) (entries). The owner's priorities are in
[devlog/queue.toml](devlog/queue.toml): keep it current, and track every thread of work started
in parallel as an `active` item. Add a devlog entry for each meaningful chunk of
work, keep the items in `devlog/items/` up to date (status, dependencies), and
regenerate the index with `nix run .#devlog-index`.
