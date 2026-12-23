# Open items

Back to the [index](index.md).

## Rules

- **The other end rule.** Compare the owner's rule with the usual game's (eliminate players
  without orbs; end as soon as one player owns every orb): game length, who wins.
- **Order of toppling.** The orb counts after a chain reaction do not depend on the order of
  toppling (as in the sandpile; to be proved), but the colours may. If so, the game needs a prescribed order
  (for instance in waves: all unstable vertices topple at once). The owner will decide after
  exploring it.

## Theory

The first theorems, argued informally in
[the decisions on the rules](entries/2026-12-23-rules-decisions.md):

- Some player can always place, so games end only through a chain reaction that never stops.
- Such a chain reaction comes within $2m - n + 1$ turns.
- During a chain reaction, only the mover's orbs move.
- A chain reaction that never stops topples every vertex infinitely often.
- Hence there are no draws: every game is won by the player whose chain reaction never stops.
- Ending the game once every vertex has one owner does not change the outcome, and makes every
  chain reaction finite. A bound on the number of topplings is still to be found.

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
