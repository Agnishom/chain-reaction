# Glossary

The whole project (the rules, the theory, the engine, the UI and the devlog) uses the standard
terms of chip-firing and sandpile theory. Chain Reaction is chip-firing on a connected graph
without a sink, plus owners. The last column gives the words of the commonly played game, for
reference only.

| Standard term            | Meaning                                                            | Usual game     |
| ------------------------ | ------------------------------------------------------------------ | -------------- |
| chip                     | a token on a vertex (a _grain_ in sandpiles)                       | orb            |
| configuration            | the number of chips on each vertex: a map $V \to \mathbb{N}$       | board          |
| adding a chip at $v$     | increasing the configuration at $v$ by one                         | placing an orb |
| threshold of $v$         | $\deg v$: the number of chips at which $v$ becomes unstable        | critical mass  |
| unstable vertex          | a vertex with at least $\deg v$ chips (ready to fire)              | unstable cell  |
| firing (toppling) $v$    | moving one chip from $v$ to each neighbour                         | exploding      |
| stable configuration     | one in which no vertex is unstable                                 | settled board  |
| stabilization            | firing unstable vertices until the configuration is stable         | chain reaction |
| odometer (firing vector) | the number of times each vertex fires during a stabilization       | —              |
| abelian property         | the result of stabilization does not depend on the order of firing | —              |

Owners have no standard counterpart; they are what Chain Reaction adds to chip-firing:

| Term    | Meaning                                                                         | Usual game |
| ------- | ------------------------------------------------------------------------------- | ---------- |
| player  | one of the $L$ participants, who take turns                                     | colour     |
| owner   | the player whose chips a nonempty vertex holds                                  | colour     |
| capture | a vertex changing owner when a chip from a vertex of another owner arrives      | conquering |
| move    | adding a chip at a vertex that is empty or owned by the mover, then stabilizing | turn       |
