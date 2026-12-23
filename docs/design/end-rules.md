# End rules: design

As decided with the owner on 2026-12-23 ([entry](../../devlog/entries/2026-12-23-end-rules-choice.md)).
The end rule, which decides when the game ends and who wins, is part of a game's setup. It is
chosen on the start screen under *Advanced*. Some of these options may go once the end-rule
study ([compare-end-rules](../../devlog/items/compare-end-rules.md)) has results.

Two things hold under every rule:

- A stabilization that never ends ends the game.
- A player who cannot add a chip anywhere is skipped. If no player can, the game ends and the
  player with the most chips wins; a tie is a draw.

Only the mover's chips move during a stabilization, so the other players' chip counts can only
fall. When a stabilization never ends, every vertex fires, and every vertex that holds chips is
then the mover's.

## The rules

- **Elimination** (the default, the classic rule). After each move, a player who owns no chips is
  out, once they have made their first move. A player who has not moved yet is never out. Players
  who are out are skipped, and the last player left wins. The mover of a stabilization that never
  ends wins.
  - Because the other players' counts only fall during a stabilization, it makes no difference
    whether a player is put out during the stabilization or after it.
  - As built: a player who finds every vertex taken before their first move is skipped, not put
    out. While such a player has not moved, neither Elimination nor One owner can end the game:
    the player is not out, and not every player has moved. Such a game ends only by a
    stabilization that never ends, or once the player has moved. Example tests in the engine
    check this case (four players on a triangle,
    `a_player_who_has_not_moved_is_skipped_not_out`). The property tests reach it as well, on
    random graphs of up to four vertices.
- **Most chips** (the rule so far). Nobody is put out. The mover of a stabilization that never
  ends wins. When nobody can place, the player with the most chips wins; a tie is a draw.
- **One owner.** Nobody is put out: a player with no chips may place again on an empty vertex.
  Once every player has moved, the game ends as soon as every chip belongs to one player, and that
  player wins. The mover of a stabilization that never ends wins.
  - With two players it is the same game as Elimination: once both have moved, one player owns
    every chip exactly when the other owns none. So it is offered only with three or more
    players, where a player with no chips can come back. The start screen disables it for two
    players, with a tooltip saying why (owner, 2026-12-23, on a side agent's note).
- **Fixed horizon.** The game ends after a fixed number of moves, *h*, set under *Advanced*. The
  player with the most chips then wins; a tie is a draw. A stabilization that never ends, on any
  move up to and including the *h*-th, wins for its mover.
  - At the horizon itself, the mover wins: if the *h*-th move's stabilization never ends, the
    game ends as an endless stabilization, not by the horizon. This is the more natural reading
    (there is no stable board to count chips on), and it is how the engine applies its steps, an
    endless stabilization first. An example test in the engine checks it
    (`an_endless_last_move_under_a_fixed_horizon_wins_for_its_mover`).
  - The default *h* is the number of vertices. *h* may be set from 1 up to the longest possible
    game, `2m − n + 1` moves (see the engine's `game` module). Past that, the rule would be Most
    chips.
- **Misère** (two players only). The mover of a stabilization that never ends loses, so the other
  player wins. Otherwise it is the same as Most chips.
  - With three or more players, an endless stabilization leaves no board to play on and no fair
    winner, so the start screen disables Misère, with a tooltip saying why. The engine rejects a
    setup with Misère and more than two players.

## How it is built (the lead's calls)

- **Engine.** `game::Setup` gains `end_rule: EndRule`, an enum of the rules above;
  `FixedHorizon` carries *h*, checked by a smart constructor. `Status::Over`'s `End` gains the
  ends the rules need: `Eliminated` (last player left), `OneOwner`, `Horizon { outcome }`, and
  `Endless { winner, mover }` for misère. Players who are out are part of the game's state, and
  turn order skips them.
- **Properties** (proptest). Each rule's end is checked as stated above, on random games:
  - Elimination puts out exactly the players with no chips who have moved, and never a player
    who has not.
  - Under every rule, a game ends within `2m − n + 1` moves.
  - Misère with two players is Most chips with the winner of an endless move swapped.
- **Protocol.** The setup sent over iroh carries the end rule, so the protocol's `VERSION` goes up
  [ref:protocol-version].
- **Lean.** The theory formalizes the Most chips rule. Formalizing the other rules is a new item
  ([lean-end-rules](../../devlog/items/lean-end-rules.md)).
- **Web.** The start screen gets a collapsed *Advanced* section holding the end rule (default
  Elimination) and, for Fixed horizon, *h*. The chosen rule is remembered with the other choices
  in local storage. During a game the rule is shown where it can be looked up (for instance in
  the game-over banner and a tooltip), and the game-over banner names the end.
  - As built: under *Advanced*, each rule is a radio button with a one-line description beside
    it. A description says what the rule is, not how to use the control, so it is not
    instruction text, and it can be read on touch screens, where tooltips do not show. A rule the
    players do not allow is disabled, and both its tooltip and its line say why. If changing the
    number of players makes the chosen rule unavailable, the rule falls back to Elimination, and
    a status line says so. The summary of *Advanced* always shows the current rule. During a
    game, an info button in the toolbar shows the rule (its tooltip names it, and its popover
    says what it is). Players who are out are faded on the scoreboard, with their chips struck
    through and an icon. Their accessible label says "out".
