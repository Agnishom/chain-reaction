# Chain Reaction: preamble

This is for anyone, human or agent, who takes over development of this project. It covers what the
project is for and the principles it is built on. It does not plan features. For the state of the
work, read `devlog/plan.md` (what is planned and open, and how it depends on what),
`devlog/index.md` (the entries, newest first) and `README.md`.

## Aim of the project

This project is about the game **Chain Reaction**, which resembles the abelian sandpile model.
Its goals are:

- **A web UI for playing the game:** multiplayer on the same computer, multiplayer over the
  network (peer to peer, with iroh or similar), and single player against an algorithm.
- **An algorithm that plays the game.**
- **A theory of the game in Lean:** precise definitions of the rules and proofs of their
  properties.
- **Interactive web pages explaining the ideas** we discover.

The game works as follows. It uses the terminology of chip-firing; see the
[glossary](docs/glossary.md).

- The game is played on a finite connected graph G with at least two vertices.
- There are L players with a distinct color each, who take turns to play.
- Each player controls tokens of their color known as chips.
- Each turn consists of adding one chip to a vertex of the graph.
- WLOG, consider the red player. The red player can only add chips to vertices that are either
  empty or already contain red chips.
- If the number of chips on a vertex reaches its degree (its threshold), it is called 'unstable'.
  An unstable vertex fires, sending one chip to each of its neighbors.
  - When a red chip is sent to a neighboring vertex that contains blue chips, all the blue chips
    in that vertex become red, and the total number of chips in that neighboring vertex increases
    by one.
  - Firing one vertex may cause another vertex to be unstable.
  - Before the next turn, the configuration must be stabilized: unstable vertices are fired until
    no vertex is unstable.
- A player who cannot add a chip to any vertex is skipped. The game ends when no player can add a
  chip.
- The game is won by the player who has the maximum number of chips when the game ends.
- If stabilization never ends, the game ends and the mover wins.

Abelian sandpile theory says that the order of firing does not matter. Currently, I do not
understand this, but one of my goals is to understand such properties. For now, no order of
firing is prescribed.

The game is usually played on a grid graph.

## Stack

- **Engine, AI and networking:** Rust, compiled to WebAssembly for the browser. Networking uses
  iroh.
- **Web UI and explainer pages:** TypeScript and Svelte, built with Vite. The game and the
  explainers share components and the same engine.
- **Theory:** Lean 4.

## Development guidelines

- **Plan, then build.** Make a reasonable plan before implementing, and pause to discuss it with
  the owner before each iteration. Questions go to the owner. Don't guess on decisions that are
  theirs.
- **Vertical slices.** Build a working end-to-end slice (rules, a playable board in the browser,
  a simple opponent) before deepening any one layer.
- **Readable, maintainable code.** Prefer general solutions, the way a Haskell programmer would,
  over clever ad-hoc tricks. Write code informed by programming languages, type theory and formal
  methods, in every language, and never code that reads like a C hacker's.
- **Use mature libraries** when they exist (Mathlib, Plausible, proptest, iroh, …). Roll your own
  only when it is trivial or there is something substantial to gain.
- **Trust tools over judgement** for mechanical work: compilers and their linters, formatters,
  type checkers, tagref and link checkers.
- **Tests.** Prioritise testing logic that could go wrong through incorrect reasoning (firing,
  captures, termination, the end of the game, the AI's search, the network protocol). Don't test
  trivial properties, or write tests which simply mirror the implementation. Prefer a property
  test over many inputs to a handful of examples, and a theorem where the proof is within reach.
- **Regression tests generalize.** When a subtle bug is found, add a test of the general
  principle it broke (a property over many inputs, or a theorem), not only of the case that
  failed.
- **Refactor along the way.** When working in an area, take the chance to reduce technical debt,
  and say what was changed. When code seems to need complex preconditions for its correct use,
  restructure it (often with types) instead of programming defensively. Remove helpers that are
  no longer needed. Avoid trivial abstractions that are used too few times, or that have no
  conceptual, organisational or performance justification.
- **Explicit bookkeeping.** Where a concept is scattered around the project, and a change must
  touch many places, keep explicit bookkeeping rather than relying on memory:
  - Link the scattered places with tags: `[tag:name]` where a concept is defined, `[ref:name]`
    wherever something depends on it. `tagref` checks that no ref is left dangling, in
    `nix flake check`.
  - Write recurring obligations down as checklists ("the rules change ⇒ the Lean theory, the
    engine, the explainers and the devlog are updated") and state in each commit that the
    relevant items were checked.
  - The checklist is `.githooks/checklist`, one item per line. A `commit-msg` hook, enabled by
    the dev shell, refuses a commit whose message lacks a trailer `Checked-<item>: checked` for
    every item. The answer is trusted: it means the committer asked themselves the item's
    question and did what it asks.
  - What can be checked mechanically is checked by tools alone, with no judgement interlaced.
- **Communicate tersely.** Updates should be short enough to audit. Recommend rather than list
  every option.
- **Version control:**
  - Maintain a git repository and commit meaningful chunks of work with meaningful messages.
  - Stage explicit paths. Never commit scratch files, logs or screenshots.
  - Never push to a remote unless the owner allows it.
- **Devlog.** Keep a devlog in `devlog/`, which serves as the way to communicate with the owner,
  as memory across sessions, and as the tracker for plans and open items:
  - *Entries* (`devlog/entries/`) record decisions and progress, one note each.
  - *Items* (`devlog/items/`) are the units of planned work (features, slices, tasks, questions,
    theorems), one note each, with a status. They form a directed acyclic graph: each item lists
    the items it depends on, so that plans, and what blocks what, are explicit. Entries name the
    items they are about.
  - Keep links navigable. A tool generates the index, the tag lists and the plan (with what is
    ready, active and blocked), and checks that every reference resolves and that the
    dependencies have no cycle.
  - The owner's priorities are kept in `devlog/queue.toml`: what happens next, and what waits for
    the owner. Every thread of work started in parallel is an item with status `active`.
- **Do not change this preamble** unless the owner asks.

### Nix

- Use Nix for everything, through a reproducible flake. Do not install anything in the global
  scope; anything that comes from another package manager (cargo, npm, lake) is used through Nix.
- Run all commands in a `nix develop` shell.
- Prefer Nix checks and the Nix way over rolling your own scripts. `nix flake check` is the single
  gate, and it runs the same checks locally and in any CI.
- Each language's dependencies are pinned once (`Cargo.lock`, the npm lockfile, the Lake
  manifest) and shared by the checks, the dev shell and `nix run`.

### Isolation

- Do not make changes outside this project directory unless requested explicitly.
- Do not read the rest of the file system or the owner's other repositories unless invited.
- Put temporary files in a scratch directory, not in the repository.
- Don't access the internet or act on the outside world (fetching from the web, calling remote
  APIs, using public relays, pushing) unless asked, or after discussing it with the owner. Nix
  fetching pinned dependencies is the expected exception. Network tests run locally.

## Programming guidelines

These apply in every language.

- **Builds.** Warnings are errors everywhere (`rustc` and Clippy, `svelte-check` and the
  TypeScript compiler, Lean), including in the flake's checks. Don't filter warnings from build
  output. Prefer a local, commented allowance of a lint to a global one.
- **Formatting and linting** are done by tools (rustfmt, Clippy, Prettier, ESLint), checked in
  `nix flake check`.
- **Type-driven development:**
  - Model the domain with algebraic data types and enumerations (players, cells, moves, outcomes,
    protocol messages).
  - Don't hide unmodelled values as strings or magic numbers; improve the model instead.
  - Leaning on partial or panicking operations (`unwrap`, `expect`, `panic!`, indexing that can go
    out of bounds, TypeScript's `!` and `any`, Lean's `get!` and `partial def`) is a smell that
    the domain needs remodelling.
  - Be honest about termination. Where a process may not terminate (a stabilization on a graph
    with no sink), say so in its type (for instance a result that reports "did not stabilise
    within n firings") rather than looping or hiding it.
  - Use the type system to remove side conditions (newtypes for indices, Lean's dependent types).
- **Wildcards.** Avoid a wildcard (`_ =>`, `default:`) in a match on a type that may gain
  variants later, where an addition would silently fall through. List the cases.
- **Functional style.** Compose the standard library (iterators and combinators in Rust,
  `List`/`Array` functions in Lean, array methods in TypeScript) rather than writing loops and
  recursion by hand. Prefer immutable data and pure functions; keep effects at the edges.

## Rust guidelines

Write Rust the way a Haskell programmer would, not the way a C programmer would: think in types,
algebraic structure and invariants, not in indices, flags and buffers.

- **Builds:**
  - `rustc` and Clippy run with `-D warnings`, with Clippy's pedantic group on. Allow a lint only
    locally, with a comment saying why.
  - `#![forbid(unsafe_code)]`.
- **Type-driven development:**
  - Model the domain with enums (sum types) and structs (product types), and make illegal states
    unrepresentable.
  - Use newtypes for distinct quantities (vertices, players, chip counts), with smart constructors
    that establish their invariants.
  - Parse, don't validate: untrusted input (a network message, a URL, user input) is turned into
    typed values once, at the boundary, and the core never re-checks it.
  - Use typestate and phantom types where they remove runtime checks (for instance, a stable
    board versus one in the middle of a stabilization).
  - Errors are values: return `Option` or `Result` with error enums, not strings. No sentinel
    values (`-1`, `usize::MAX`), and no boolean flags where an enum says more.
  - `unwrap`, `expect`, `panic!` and indexing that can fail are a smell that the types need
    remodelling.
- **Wildcards.** No `_ =>` on our own enums: list the variants, so that adding one is a compile
  error wherever it matters. Enable Clippy's `wildcard_enum_match_arm`.
- **Style:**
  - Prefer expressions to statements: `match`, `if let` and `let … else` rather than flag
    variables and early-exit bookkeeping.
  - Use iterators and combinators (`map`, `filter_map`, `flat_map`, `fold`, `scan`, `zip`) rather
    than index loops, and `Option`/`Result` combinators and `?` rather than nested matches.
  - Immutable by default. `mut` is local and has a reason.
  - Write pure functions that return new values. Where in-place mutation is needed for
    performance, encapsulate it behind a pure interface, in the spirit of Haskell's `ST`.
  - Use traits as type classes, and generics to state abstractions once (for instance a graph
    trait shared by grids and arbitrary graphs, a game trait the search is generic over). Write
    down a trait's laws in its documentation, and check them with property tests.
  - Avoid webs of `Rc<RefCell<…>>` and shared mutable state: let ownership follow the data flow.
- **Effects at the edges.** The engine crate is pure. Asynchronous code (iroh) and the WebAssembly
  bindings live in their own crates.
- **Algorithms from theory.** State each algorithm's invariants, preconditions and postconditions
  in its documentation, check them with property tests (proptest), and link them to the Lean
  theorems that justify them.
- **The interface types are generated.** The TypeScript types for the WebAssembly interface are
  generated from the Rust types, and a check fails when they are stale.

## Engine guidelines

- **A pure, deterministic core.** The engine (rules, moves, firing, end of game) does no I/O and
  uses no hidden randomness. The UI, the AI, the network layer and the explainers all go through
  its interface.
- **The theory and the engine agree.** Where the Lean definitions and the engine describe the same
  thing, test them against each other (for instance, random games replayed in both).
- **Performance matters** for the AI's search. Gain it through better algorithms and
  representations, not low-level tricks. Any optimisation that obscures the code is isolated,
  benchmarked (see Performance), and tested against the straightforward version.

## Lean theory guidelines

The theory (definitions of the rules, theorems about the game) lives in Lean and is checked by
`nix flake check`.

- **A proof pearl.** The theory should be pleasant to read: Unicode notation and infix operators
  where they help, names that say what a lemma states, a module comment saying what each file is
  about, and verified examples beside the definitions they illustrate.
- **Sanity-check examples.** When a new definition is introduced, add small examples that check
  it on concrete boards, by evaluation (`rfl`, `decide`, `#guard`) or by instantiating its lemmas.
  A definition without one is not done. An example must live where its statement could fail: a
  property about captures needs a board where a capture happens.
- **Good functional programming.** Write definitions the way a Haskell programmer would: compose
  the standard library rather than rolling your own recursion, and use generalised field
  notation (`x.f`) and pipelines (`|>`, `∘`, `<$>`).
- **Good Lean hygiene, in the spirit of Chlipala.** Let the machine grind the boring proofs:
  - Characterise each definition by a few lemmas (what it returns, when it fails), stated so that
    automation can use them, and register them (`@[simp]`, `@[grind]`) as hints.
  - Build the tactics and simp sets the development needs, and let `simp`, `omega`, `decide` and
    `grind` do the routine steps.
  - Proofs should be short. A long manual proof is a sign that a lemma, a hint or a better
    definition is missing.
- **State results at the most general level that stays clean** (an arbitrary finite graph, any
  number of players), and specialise to grids only where the grid matters.
- **Theorems over fragments.** A clean theorem for a restricted setting is worth stating even
  when it fails in general: take the restriction as a named hypothesis, and put a counterexample
  beyond it beside it. (For instance: chip counts may obey the abelian property while the colours
  do not.)
- **Definitions that connect.** Prefer a definition built from a few well-known library notions
  (lists, finite sets, functions, Mathlib's graphs) that is easy to understand and inherits the
  library's lemmas, over a new inductive definition from which everything must be rederived. Don't
  overdo generality or minimality.

## Web UI guidelines

- **Three ways to play:** hot-seat on one computer, peer to peer over the network, and against
  the algorithm. They share one board view and differ only in where moves come from.
- **The UI holds no game logic.** It shows the engine's state and submits moves to it.
- **Make stabilization visible.** Animate firing so the player can see what a move did: which
  vertices fired and which vertices changed owner, wave by wave, with a way to replay or skip it.
- **Easy start.** One click to a game with sensible defaults (grid size, players, difficulty),
  which the player can then adjust. Don't make the player state what is obvious.
- **No instruction text.** Don't explain controls in captions ("click to…"). Use well-known
  patterns: hover states, cursors, standard icons, and tooltips on icon-only buttons.
- **Status at a glance:** whose turn it is, and each player's chip count.
- **Accessible and robust.** Players are distinguishable without colour too (a shape or letter
  per player). Pointer, touch and keyboard all work. Layouts work at phone width, in light and
  dark themes.
- **Check changes in the browser**, not only through types and tests.

## Networked play guidelines

- **Peer to peer**, with iroh or a similar library; no game server of our own.
- **Redundancy is welcome.** Game states are small, so messages may carry more than the latest
  move: the whole history of the game, the resulting state, or both. Redundancy lets peers detect
  divergence and recover from it.
- **Peers are untrusted.** A received state is never adopted just because it was received. The
  receiving peer validates it with the engine: the history extends its own unaltered, every new
  move is legal, and any state sent is the one the engine computes from that history. A message
  that fails validation is reported, not obeyed.
- **A game is its setup and its history:** the graph, the players and the moves made. Games can
  be replayed and resumed from these, and messages that carry a history carry the setup too, so
  that it is validated as well.
- **Explicit failure.** Disconnection, reconnection and protocol version mismatches are modelled
  and shown to the player, never silently ignored.
- **Joining is simple:** share a link or ticket.

## Algorithm guidelines

- **Same rules, same engine.** The algorithm chooses among the legal moves the engine reports and
  sees only the game state.
- **Start simple.** A random player and a greedy player first, then search (minimax with
  alpha-beta pruning, or Monte Carlo tree search) with an explicit evaluation function.
- **Strength is measured, not asserted.** Play the algorithm against the baselines on fixed seeds
  and record the results in the devlog.
- **Deterministic given a seed**, so that games can be replayed.
- **Responsive in the browser.** The search runs off the main thread (a Web Worker) with a time
  budget, so the UI never freezes.

## Explainer pages

- **The real engine drives the interactive boards**, so what an explainer shows is what the game
  does.
- **Every claim states its status:** proved (with a link to the Lean theorem), observed in
  experiments (with a link to the experiment), or conjectured.
- **Rigour with clarity.** Follow the documentation guidelines below: define each notion before
  using it, and keep the precise statement within reach of the intuitive one.

## Performance and benchmarks

- **Two benchmark suites:** a quick one, under a minute, for frequent runs, and a full one.
  Baselines are kept in git.
- **Mind Goodhart's law.** Don't tune to the benchmarks in a way that hides fundamental flaws.
  Report regressions and their causes honestly.

## Documentation

- **Theoretical exposition.** Write the theory (the Lean modules and their comments, design notes
  and the explainer pages' precise statements) as if it were to be reviewed by a competent
  theoretical computer scientist: precise definitions and statements, nothing hand-waved.
  - A competent reader does not know our abstractions, nor sandpile theory. Define each notion
    before relying on it, or point to its definition, and back intuitive wording with a rigorous
    definition the reader can check when in doubt.
  - Add examples and exposition that bring out the key ideas, without overdoing it.
  - Where an important distinction or consequence rests on an idea, explain that idea carefully,
    in its precise terms.
- **Generate rather than copy.** Generate documentation from code and data wherever possible
  (API docs from doc comments, benchmark plots from their data, the devlog index from its notes).
- **Positions as examples.** Keep a few named boards and positions that illustrate the rules and
  the theorems (a capture, a long stabilization, a counterexample), shared by the tests, the Lean
  examples and the explainers. Ask before adding a new kind of example.
- **Architecture and algorithm documents.** `docs/architecture.md` describes the web app as
  built, from the engine to the UI, and `docs/algorithm.md` the algorithm that plays the game. A
  commit that changes what one of them describes updates it. Decisions and their reasons stay in
  the design notes in `docs/design/`.
