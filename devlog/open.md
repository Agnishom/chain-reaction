# Open items

Back to the [index](index.md).

## Rules

- **Connected graphs.** Restrict the game to connected graphs with at least two vertices? See
  [the decisions](entries/2026-12-23-rules-decisions.md#assumptions-to-confirm).
- **The other end rule.** Compare the owner's rule with the usual game's (eliminate players
  without orbs; end as soon as one player owns every orb): game length, who wins.
- **Order of toppling.** The orb counts after a chain reaction do not depend on the order of
  toppling (as in the sandpile; to be proved), but the colours may. If so, the game needs a prescribed order
  (for instance in waves: all unstable vertices topple at once). The owner will decide after
  exploring it.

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
