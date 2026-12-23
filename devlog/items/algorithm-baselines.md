+++
title = "Random and greedy players, and a match runner"
kind = "task"
status = "active"
depends_on = ["engine-rules"]
+++

# Random and greedy players, and a match runner

The baselines against which the algorithm's strength is measured, on fixed seeds.

**Running (2026-12-23):** the owner asked for an hour of autonomous work on the algorithm. A
workflow (run `wf_8e78d451-6aa`) builds `crates/ai` on the branch `ai-baselines`, in a separate
git worktree so as not to collide with the boards and end-rules workflow. The design is in
`docs/design/algorithm.md` on that branch. To resume without the session: `git worktree list`,
or check out `ai-baselines`, then run `cargo test -p chain-reaction-ai` and the arena.
