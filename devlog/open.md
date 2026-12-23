# Open items

Back to the [index](index.md).

## Rules (owner's decisions, needed before the engine)

- **Chain reactions that never stabilise.** The board has no sink, so once there are enough orbs,
  toppling can go on forever (in the abelian sandpile, a graph without a sink stabilises only
  below a threshold number of chips). What happens then? The usual game ends as soon as one
  player owns every orb.
- **When the game ends.** The preamble ends the game when the next player cannot place an orb,
  that is, when every vertex is owned by someone else. The usual game instead eliminates a player
  who has no orbs left (after everyone has had a first turn) and ends with one player left. Which
  one?
- **Orbs per turn.** "Placing orbs": one orb per turn, as usual?
- **Order of toppling.** The orb counts after a chain reaction do not depend on the order of
  toppling (as in the sandpile), but the colours may. If so, the game needs a prescribed order
  (for instance in waves: all unstable vertices topple at once). To be settled by a first
  theorem or counterexample.

## Infrastructure

- **Mathlib.** The theory will probably want Mathlib (graphs, finite sets). Packaging it so that
  the Nix checks stay pure is to be decided.
- **iroh in the browser** needs relays. Use public relays (needs the owner's approval), or host
  our own?
- **Commit checklists.** The preamble asks for checklists stated in each commit; the mechanism
  (for instance a `commit-msg` hook from the dev shell) is to be decided.
- **Theory against engine.** How to test the Lean definitions against the Rust engine (for
  instance, a Lean executable replaying the same random games).
- **TypeScript guidelines.** A TypeScript section in the preamble, like the Rust one, was offered.
- **Editor setup.** The Lean VS Code extension expects `elan`; with direnv (`.envrc` is present),
  the editor can use the dev shell's toolchain instead.
- **CI.** None yet; `nix flake check` is the gate.
