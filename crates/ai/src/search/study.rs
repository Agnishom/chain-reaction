//! The study of a position: one consistent analysis of every move, for a player who need not be
//! the one to move, for the analysis mode of the web app (`docs/design/analysis-mode.md`).
//!
//! A [`Study`] values the moves of a position, the *root*, for one player, the *viewer*, with the
//! machinery of [`Search`](super::Search) and the viewer as its root player: the same [`Value`]s
//! (plies counted from the root, so a move that wins at once is worth [`Value::Won`]` { ply: 1 }`),
//! and the same paranoid reduction (positions where the viewer is to move are max nodes, all
//! others min nodes). What it adds is a horizon counted in the viewer's turns, exact values for
//! every move, lines, spreads, and the expansion of any node of the tree below the root.
//!
//! **Steps.** A search to a fixed number of plies stops at positions where different players are
//! to move, so its values flip with whose turn the horizon falls on: right after the viewer's move
//! the viewer looks well off, right after a reply badly. A study counts its depth in *steps*
//! instead. A step runs from a position where the viewer is to move (or from the root) to the next
//! position where the viewer is to move, so it holds the viewer's move and the replies of every
//! other player who moves before the viewer's next turn, however many players there are and
//! whoever is skipped or out. It also ends after as many plies as there are players without the
//! viewer moving: the viewer is then skipped (it has no chip and no empty vertex is left, which
//! only happens under the rules where nobody is put out), and may stay skipped for the rest of the
//! game, so the step must end somewhere.
//!
//! Precisely, the horizon of a position is a pair `(s, k)` of the steps left, `s ≥ 1`, and the
//! plies played in the current step, `k ≥ 1`; the moves of the root have `(r, 1)` in a study to
//! `r` steps. A position whose horizon is `(s, k)` and where someone is to move is a *step
//! boundary* if the viewer is to move or `k` is the number of players. A boundary with `s = 1` lies
//! on the horizon; any other boundary gives its children `(s − 1, 1)`, and a position that is not
//! a boundary gives them `(s, k + 1)`. The *depth-`r` value* of a position is its exact value if
//! it is decided (see [`super`]), its estimate if it lies on the horizon, and otherwise the
//! greatest (viewer to move) or least (another player) depth-`r` value of its children. So every
//! estimate is read at a position where the viewer is to move, except where the viewer is
//! skipped.
//!
//! **One consistent tree.** [`Study::rank`] gives every move of the root its depth-`r` value,
//! computed exactly: each in the full window, not in the window `(best so far, +∞)` that
//! [`Search`](super::Search) uses at its root, which only bounds the moves it cannot choose.
//! [`Study::expand`] gives every move of any node below the root its depth-`r` value too, with the
//! horizons the node's position has in the root's tree. So the values of the whole tree are one
//! minimax: the value of a node within the horizon is the best of its children's for the player to
//! move there, and a move's value is its best reply's. A node that lies on the horizon, or below a
//! node that does, has no children in the depth-`r` tree; expanding it studies it afresh one step
//! deep, and says so ([`Reach::Beyond`]): those values need not agree with the node's.
//!
//! **Lines.** With each move comes its *line*: the moves expected after it, down to a decided
//! position or the horizon. At each position of the line the next move is the first of its
//! children, in the order in which the search visits them, whose value is the position's; so the
//! line's last position has the move's value, and the second move of a move's line is the first
//! move of the expansion of the node after it (the expansion lists equal moves in the same order).
//!
//! **Ties and order.** The moves come best first for the player to move (the greatest value for
//! the viewer if the viewer is to move, the least otherwise, the paranoid assumption), grouped into
//! runs of equal value ([`Tie`]). Within a run they keep the search order: at the root, by leaf
//! value, best first for the player to move, ties broken by keys drawn from the generator (as in
//! [`Search`](super::Search), so for the player to move the first move of a ranking is the move
//! [`alpha_beta_in_steps`] chooses with the same generator); below the root, by leaf value alone,
//! ties in the engine's order of the legal moves.
//!
//! **Spreads.** The first few moves of a ranking, and the first move of each of its first few runs
//! (which stands for its run, whose card shows it), also carry their [`Spread`]: the least and the
//! greatest depth-`r` value of the moves that can follow them, the replies. The move's value is
//! one of the two, since the player who replies takes the least (another player) or the greatest
//! (the viewer); the other is found by a search of the same position for the other side. A move
//! after which nobody can reply within the horizon (the game is over, the viewer is out, or the
//! position lies on the horizon) has the spread of its value alone. So a safe move and a gamble
//! with the same value have different spreads.
//!
//! **Determinism and cost.** Under no budget, or one large enough, a ranking or an expansion to
//! `r` steps is a function of the position, the viewer, `r`, the node and the generator's state
//! when the study was made. Under a time budget it either completes, with that result, or fails
//! with [`Exhausted`]; only the depth reached in a given time depends on the machine. A ranking is
//! *final* when no line reached the horizon ([`Certainty::Exact`]): a deeper study visits the same
//! positions with the same values. A step costs a power of the number of moves per player, so the
//! depth grows slowly: see `docs/algorithm.md` for what a second reaches.

use std::num::NonZeroU32;

use chain_reaction_engine::game::{Game, Status};
use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::Player;

use super::{Certainty, Child, Horizon, Searcher, Side, Trace, Value, Window, root_children};
use crate::agent::{SeededRng, Turn};
use crate::budget::{Budget, Clock, Exhausted, Meter, Unclocked};
use crate::evaluation::exact;
use crate::nonempty::NonEmpty;

/// The horizon of a position in a study: the steps left and the plies played in the current step,
/// out of a round of as many plies as there are players (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Steps {
    left: NonZeroU32,
    plies: u32,
    round: u32,
}

impl Steps {
    /// The horizon of the root's moves in a study to `steps` steps, among `round` players.
    fn first(steps: NonZeroU32, round: u32) -> Self {
        Self {
            left: steps,
            plies: 1,
            round,
        }
    }
}

impl Horizon for Steps {
    fn below(self, mover: Player, root: Player) -> Option<Self> {
        if mover == root || self.plies >= self.round {
            NonZeroU32::new(self.left.get() - 1).map(|left| Self {
                left,
                plies: 1,
                ..self
            })
        } else {
            Some(Self {
                plies: self.plies.saturating_add(1),
                ..self
            })
        }
    }
}

/// A line recorded from its end, as a search returns from its leaves: the moves in reverse order.
struct Reversed<V>(Vec<V>);

impl<V> Trace<V> for Reversed<V> {
    fn leaf() -> Self {
        Self(Vec::new())
    }

    fn through(vertex: V, Self(mut moves): Self) -> Self {
        moves.push(vertex);
        Self(moves)
    }
}

impl<V> Reversed<V> {
    /// The moves in the order they are played.
    fn into_line(self) -> Vec<V> {
        let Self(mut moves) = self;
        moves.reverse();
        moves
    }
}

/// The least and the greatest value, for the viewer, of the replies to a move.
///
/// Invariant: `worst ≤ value ≤ best`, where `value` is the move's, which is `worst` when another
/// player replies and `best` when the viewer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The least value of a reply.
    pub worst: Value,
    /// The greatest value of a reply.
    pub best: Value,
}

/// A move of a ranking: its value for the viewer, the line expected after it, and its spread if
/// it is one of the first few.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Studied<V> {
    /// The move.
    pub vertex: V,
    /// Its depth-`r` value for the viewer, plies counted from the study's root.
    pub value: Value,
    /// The moves expected after it, in order, down to a decided position or the horizon.
    pub line: Vec<V>,
    /// The spread of its replies, for the first few moves of the ranking and the first move of
    /// each of its first few runs.
    pub spread: Option<Spread>,
}

/// A run of moves of equal value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tie<V> {
    /// Their value.
    pub value: Value,
    /// The moves, in the search order.
    pub moves: NonEmpty<Studied<V>>,
}

/// Every move of a node, valued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranking<V> {
    /// The player to move at the node.
    pub mover: Player,
    /// Every legal move once, in runs of equal value, best first for `mover`; consecutive runs
    /// differ in value.
    pub ties: NonEmpty<Tie<V>>,
    /// Whether every line reached a decided position: if so, a deeper study gives the same.
    pub certainty: Certainty,
    /// The nodes played.
    pub nodes: u64,
}

impl<V> Ranking<V> {
    /// Every move, best first.
    pub fn moves(&self) -> impl Iterator<Item = &Studied<V>> {
        self.ties.iter().flat_map(|tie| tie.moves.iter())
    }

    /// Whether a deeper study would give the same values: no line reached the horizon.
    #[must_use]
    pub fn is_final(&self) -> bool {
        self.certainty == Certainty::Exact
    }
}

/// Where an expanded node lies in the tree of the study's depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Within the horizon: its moves have the values of the study's tree.
    Within,
    /// On the horizon or below it: its moves are studied afresh one step deep, and their values
    /// need not agree with the node's.
    Beyond,
}

/// The moves of a node below the root, valued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expansion<V> {
    /// The moves.
    pub ranking: Ranking<V>,
    /// Whether the values are those of the study's tree.
    pub reach: Reach,
}

/// Why a node cannot be expanded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpandError {
    /// The move at `index` of the path is not a legal move of the position before it.
    Illegal {
        /// Its position in the path, from 0.
        index: usize,
    },
    /// The node is decided for the viewer (the game is over, or the viewer is out): no move
    /// changes its value, so it has no children in the study.
    Decided,
    /// The budget ran out.
    Exhausted,
}

/// The study of a position for a viewer: the position, and the search order of its moves, drawn
/// once from a generator. Rankings and expansions to any number of steps are made from it.
pub struct Study<'t, G: Graph> {
    root: &'t Game<G>,
    viewer: Player,
    mover: Player,
    /// The number of players: the plies of a round.
    round: u32,
    /// The root's moves in search order.
    children: NonEmpty<Child<'t, G>>,
}

impl<'t, G: Graph + Clone> Study<'t, G> {
    /// The study of `turn` for `viewer`, the ties of its root's search order broken by `rng`.
    pub fn new(turn: &'t Turn<'_, G>, viewer: Player, rng: &mut SeededRng) -> Self {
        Self {
            root: turn.game(),
            viewer,
            mover: turn.player(),
            round: round(turn.game()),
            children: root_children(turn, viewer, rng),
        }
    }

    /// Every move of the root with its depth-`steps` value, line and (for the first `spreads`, and
    /// the first move of each of the first `spreads` runs) spread, within `budget` (see the module
    /// documentation).
    ///
    /// # Errors
    ///
    /// [`Exhausted`], if the budget runs out first.
    pub fn rank<C: Clock>(
        &self,
        steps: NonZeroU32,
        budget: &Budget<C>,
        spreads: usize,
    ) -> Result<Ranking<G::Vertex>, Exhausted> {
        Searcher::new(self.viewer, Meter::start(budget)).rank(
            &self.children,
            self.mover,
            Steps::first(steps, self.round),
            spreads,
        )
    }

    /// Every move of the node reached from the root by `path`, with its depth-`steps` value in
    /// the root's tree if the node is within the horizon (otherwise studied afresh one step
    /// deep), its line and (for the same moves as [`Study::rank`]) its spread, within `budget`. The
    /// empty path is the root, and gives [`Study::rank`]'s ranking.
    ///
    /// # Errors
    ///
    /// A move of the path that is not legal, a node decided for the viewer, or a budget that runs
    /// out first.
    pub fn expand<C: Clock>(
        &self,
        path: &[G::Vertex],
        steps: NonZeroU32,
        budget: &Budget<C>,
        spreads: usize,
    ) -> Result<Expansion<G::Vertex>, ExpandError> {
        let first = Steps::first(steps, self.round);
        if path.is_empty() {
            return self
                .rank(steps, budget, spreads)
                .map(|ranking| Expansion {
                    ranking,
                    reach: Reach::Within,
                })
                .map_err(|Exhausted| ExpandError::Exhausted);
        }
        let (node, horizon) = self.node(path, first)?;
        let Some(turn) = Turn::of(&node) else {
            return Err(ExpandError::Decided);
        };
        let (below, reach) = match horizon {
            Some(below) => (below, Reach::Within),
            None => (Steps::first(NonZeroU32::MIN, self.round), Reach::Beyond),
        };
        let mover = turn.player();
        let side = Side::of(mover, self.viewer);
        let ply = u32::try_from(path.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        let children = turn
            .moves()
            .map(|(vertex, game)| Child::new(*vertex, game, ply, self.viewer))
            .sorted_by(|a, b| side.order(a.value, b.value));
        Searcher::new(self.viewer, Meter::start(budget))
            .rank(&children, mover, below, spreads)
            .map(|ranking| Expansion { ranking, reach })
            .map_err(|Exhausted| ExpandError::Exhausted)
    }

    /// Where the node reached from the root by `path` lies in the tree of a study to `steps`
    /// steps: what [`Study::expand`] would say of it, without searching anything. The root is
    /// within. A node within at some number of steps is within at every greater number, and the
    /// expansions of a node beyond at several numbers of steps are the same.
    ///
    /// # Errors
    ///
    /// A move of the path that is not legal, or a node decided for the viewer, as
    /// [`Study::expand`] refuses them.
    pub fn reach(&self, path: &[G::Vertex], steps: NonZeroU32) -> Result<Reach, ExpandError> {
        if path.is_empty() {
            return Ok(Reach::Within);
        }
        let (_, horizon) = self.node(path, Steps::first(steps, self.round))?;
        Ok(if horizon.is_some() {
            Reach::Within
        } else {
            Reach::Beyond
        })
    }

    /// The node reached from the root by the non-empty `path`, whose root's moves have the
    /// horizon `first`, with the horizon of its own moves (none on the horizon or below it); or
    /// why it cannot be expanded: a move of the path is not legal, or the node is decided for the
    /// viewer.
    fn node(
        &self,
        path: &[G::Vertex],
        first: Steps,
    ) -> Result<(Game<G>, Option<Steps>), ExpandError> {
        // Each position along the path, with the horizon of its children: the root's are
        // `first`, and a position on the horizon gives none.
        let (node, horizon) = path.iter().enumerate().try_fold(
            (self.root.clone(), Some(first)),
            |(game, horizon), (index, &vertex)| {
                let (after, _) = game
                    .play(vertex)
                    .map_err(|_| ExpandError::Illegal { index })?;
                let below = match after.status() {
                    Status::ToMove { player, .. } => {
                        horizon.and_then(|h| h.below(*player, self.viewer))
                    }
                    Status::Over { .. } => None,
                };
                Ok((after, below))
            },
        )?;
        if exact(&node, self.viewer).is_some() || Turn::of(&node).is_none() {
            return Err(ExpandError::Decided);
        }
        Ok((node, horizon))
    }
}

/// Plain alpha-beta to `steps` steps for the player to move, with no budget, as
/// [`Search`](super::Search) searches its root (each move after the first in the window
/// `(best so far, +∞)`): the first move in the search order with the greatest depth-`steps`
/// value, and that value. The search order is the study's, drawn from `rng`, so a study of `turn`
/// for its player with the same generator ranks this move first.
pub fn alpha_beta_in_steps<G: Graph + Clone>(
    turn: &Turn<'_, G>,
    steps: NonZeroU32,
    rng: &mut SeededRng,
) -> (G::Vertex, Value) {
    let children = root_children(turn, turn.player(), rng);
    // An unlimited meter is never exhausted; the first move as a leaf would stand in.
    Searcher::<Unclocked>::new(turn.player(), Meter::unlimited())
        .best(&children, Steps::first(steps, round(turn.game())))
        .unwrap_or_else(|Exhausted| (children.head().vertex, children.head().value))
}

/// The number of players of a game: the plies of a round.
fn round<G: Graph + Clone>(game: &Game<G>) -> u32 {
    u32::try_from(game.setup().players().all().count()).unwrap_or(u32::MAX)
}

impl<C: Clock> Searcher<'_, C> {
    /// The ranking of the moves `children` of a node where `mover` is to move, each searched with
    /// the horizon `below` in the full window, with the spreads of the first `spreads` and of the
    /// first move of each of the first `spreads` runs.
    fn rank<G: Graph + Clone>(
        &mut self,
        children: &NonEmpty<Child<'_, G>>,
        mover: Player,
        below: Steps,
        spreads: usize,
    ) -> Result<Ranking<G::Vertex>, Exhausted> {
        self.certainty = Certainty::Exact;
        let side = Side::of(mover, self.root);
        let valued = children.try_map(|child| {
            self.value(*child, below, Window::FULL).map(
                |(value, line): (Value, Reversed<G::Vertex>)| (*child, value, line.into_line()),
            )
        })?;
        let ordered = valued.sorted_by(|a, b| side.order(a.1, b.1));
        // The moves that get a spread: the first `spreads`, and the first of each of the first
        // `spreads` runs, which stands for its run.
        let measured = ordered
            .iter()
            .scan(None, |last: &mut Option<Value>, &(_, value, _)| {
                let head = *last != Some(value);
                *last = Some(value);
                Some(head)
            })
            .scan(0usize, |runs, head| {
                *runs += usize::from(head);
                Some(head && *runs <= spreads)
            })
            .enumerate()
            .map(|(index, head)| index < spreads || head)
            .collect::<Vec<bool>>();
        let mut spread_of = ordered
            .iter()
            .zip(&measured)
            .filter(|(_, measured)| **measured)
            .map(|(&(child, value, _), _)| self.spread(child, value, below))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter();
        let mut measured = measured.into_iter();
        let studied = ordered.into_map(|(child, value, line)| Studied {
            vertex: child.vertex,
            value,
            line,
            spread: if measured.next().unwrap_or(false) {
                spread_of.next()
            } else {
                None
            },
        });
        Ok(Ranking {
            mover,
            ties: studied
                .grouped_by(|a, b| a.value == b.value)
                .into_map(|moves| Tie {
                    value: moves.head().value,
                    moves,
                }),
            certainty: self.certainty,
            nodes: self.meter.spent(),
        })
    }

    /// The spread of the move to `child`, whose value searched with the horizon `horizon` is
    /// `value`: the other extreme of its children's values comes from a search of its position
    /// for the other side.
    fn spread<G: Graph + Clone>(
        &mut self,
        child: Child<'_, G>,
        value: Value,
        horizon: Steps,
    ) -> Result<Spread, Exhausted> {
        let alone = Spread {
            worst: value,
            best: value,
        };
        let Some(player) = child.mover() else {
            return Ok(alone);
        };
        let Some(below) = horizon.below(player, self.root) else {
            return Ok(alone);
        };
        let side = Side::of(player, self.root).opposite();
        let (other, ()) = self.expand(child, side, below, Window::FULL)?;
        Ok(Spread {
            worst: value.min(other),
            best: value.max(other),
        })
    }
}
