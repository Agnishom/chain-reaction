//! Search: depth-limited alpha-beta with iterative deepening, under a budget.
//!
//! **Values.** Every position is valued from the point of view of the *root player*, the player
//! to move where the search starts, as a [`Value`]: a position *decided* for the root player (the
//! game is over, or the root player is out; see [`crate::evaluation`]) is a loss, a draw (at 0)
//! or a win, and a win sooner (a loss later) is worth more; a position at the search's horizon is
//! the evaluation's estimate. A decided position is never expanded: a player who is out stays
//! out, so every line below it is lost too.
//!
//! **The paranoid reduction.** With three or more players, every other player is assumed to play
//! against the root player: positions where the root player is to move are *max* nodes, all
//! others *min* nodes. With two players this is minimax. A paranoid [`Value::Won`] is a forced
//! win against any play of the others; a paranoid loss need not be one, since the others need
//! not cooperate.
//!
//! **Minimax at depth `d`.** The depth-`d` value of a position is its exact value if it is
//! decided, its estimate if `d = 0`, and otherwise the greatest (max node) or least (min node)
//! depth-`(d − 1)` value of the positions after its legal moves. The move chosen at depth `d` is
//! one of the root's moves with the greatest depth-`(d − 1)` value.
//!
//! **Alpha-beta.** [`alpha_beta`] computes the depth-`d` value of the root exactly, and chooses
//! the first move with that value in the search order, without visiting positions that cannot
//! change it (fail-soft alpha-beta: a search of a position in the window `(α, β)` returns its
//! value if it lies strictly inside, and otherwise a bound on the same side of the window).
//!
//! **Move ordering** comes from the evaluation: at a max node the moves whose results estimate
//! best for the root player are searched first, at a min node those that estimate worst. At the
//! root, ties are broken by keys drawn from the generator, once per choice, so that equal moves
//! are chosen uniformly and the choice is a function of the seed.
//!
//! **Iterative deepening.** [`Search`] searches to depth 1, 2, 3, … in turn, each a full
//! alpha-beta search, until the budget runs out, the maximum depth is reached, the move is
//! forced, or a search's result is *final*: deeper searches would give the same value and the
//! same move. It plays the move of the deepest search that completed; a search cut off by the
//! budget is discarded. The search to depth 1 needs no nodes beyond the turn's own moves, so it
//! always completes.
//!
//! A depth-`d` result is final in two cases:
//!
//! - **Exact:** every line the search visited reached a decided position, so no position was
//!   valued at the horizon, and a deeper search visits the same positions with the same values.
//! - **Decisive:** the value is [`Value::Won`]` { ply: p }` or [`Value::Lost`]` { ply: p }`, with
//!   `p ≤ d`. A win at the root means that the root player has a strategy that wins within `p`
//!   moves against every play of the others: a value at the horizon is an estimate, below every
//!   win, so every line of that strategy ends, within the depth, in a game that is over. A deeper
//!   search finds the same strategy, and no faster one, since a win within `q < p` moves would
//!   have been found within depth `d` too. Symmetrically, a loss within `p` moves means that the
//!   others can beat the root player (win, or put it out) within `p` moves whatever it plays,
//!   and no slower loss exists. The same holds of each of the root's moves whose value is the root's, while the
//!   others stay below it (a win found deeper takes more than `d ≥ p` moves); so the best moves
//!   are the same at every greater depth, and the first of them in the search order, which does
//!   not change from one depth to the next, is the move chosen.
//!
//! **Cost.** A node is one move played through the engine (see [`crate::budget`]); expanding a
//! position plays all its legal moves at once, so that they can be ordered.

pub mod study;

use std::cmp::Ordering;
use std::num::NonZeroU32;

use chain_reaction_engine::game::{Game, Status};
use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::Player;
use rand::RngExt;

use crate::agent::{Agent, SeededRng, Turn};
use crate::budget::{Budget, Clock, Exhausted, Meter, Unclocked};
use crate::evaluation::{Score, exact, score};
use crate::nonempty::NonEmpty;

/// The number of moves from the root of a search to a position.
pub type Ply = u32;

/// The value of a position to the root player of a search. The order is the root player's
/// preference: losses (sooner worse), then estimates (lower worse), then wins (sooner better).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    /// Lost, `ply` moves from the root: the game is over and someone else won, or the root
    /// player is out.
    Lost {
        /// How far from the root.
        ply: Ply,
    },
    /// An estimate, or a draw at 0.
    Estimate(i64),
    /// The game is over, won, `ply` moves from the root.
    Won {
        /// How far from the root.
        ply: Ply,
    },
}

impl Value {
    /// The least value: lost at the root itself, before any move. No search returns it, so it
    /// serves as −∞.
    const BOTTOM: Self = Self::Lost { ply: 0 };

    /// The greatest value: won at the root itself, before any move. No search returns it, so it
    /// serves as +∞.
    const TOP: Self = Self::Won { ply: 0 };

    /// The value of a position `ply` moves from the root, scored `score` for the root player.
    #[must_use]
    pub fn of(score: Score, ply: Ply) -> Self {
        match score {
            Score::Lost => Self::Lost { ply },
            Score::Estimate(estimate) => Self::Estimate(estimate),
            Score::Won => Self::Won { ply },
        }
    }

    /// Whether the value is a win or a loss, as opposed to an estimate or a draw: a decided
    /// position, within reach of the root whatever the others play (a win) or whatever the root
    /// player plays (a loss).
    #[must_use]
    pub fn is_decisive(self) -> bool {
        match self {
            Self::Lost { .. } | Self::Won { .. } => true,
            Self::Estimate(_) => false,
        }
    }

    /// A key whose order is the order of values: the kind of value, then the quantity that the
    /// root player prefers greater within it.
    fn key(self) -> (u8, i64) {
        match self {
            Self::Lost { ply } => (0, i64::from(ply)),
            Self::Estimate(estimate) => (1, estimate),
            Self::Won { ply } => (2, -i64::from(ply)),
        }
    }
}

impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Whether a search reached the end of every line it visited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    /// Every position the search valued was decided: the value is the exact
    /// (paranoid) value of the root, and a deeper search would give the same.
    Exact,
    /// Some position was valued by the evaluation, at the horizon.
    Estimated,
}

/// What a search found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Analysis<V> {
    /// The move chosen.
    pub best: V,
    /// Its value: the depth-`depth` value of the root.
    pub value: Value,
    /// The depth of the deepest search that completed.
    pub depth: NonZeroU32,
    /// Whether that search saw the end of every line.
    pub certainty: Certainty,
    /// The nodes played, including those of a search cut off by the budget.
    pub nodes: u64,
}

/// The agent that searches: alpha-beta with iterative deepening, under a budget, to at most a
/// maximum depth (see the module documentation).
///
/// Under [`Budget::Nodes`] its choice is a function of the turn and the seed, and it is an
/// [`Agent`]. Under [`Budget::Time`] its choice depends on the machine and its load too, so it is
/// not an agent, and a game it plays replays only from the recorded moves, not from the seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Search<C = Unclocked> {
    /// What one choice may spend.
    pub budget: Budget<C>,
    /// The deepest search to make.
    pub max_depth: NonZeroU32,
}

impl Search {
    /// A search that may play `nodes` nodes per choice, to any depth.
    #[must_use]
    pub fn with_nodes(nodes: u64) -> Self {
        Self {
            budget: Budget::Nodes(nodes),
            max_depth: NonZeroU32::MAX,
        }
    }
}

impl<C: Clock> Search<C> {
    /// Searches `turn` by iterative deepening, and reports the deepest search that completed.
    pub fn analyse<G: Graph + Clone>(
        &self,
        turn: &Turn<'_, G>,
        rng: &mut SeededRng,
    ) -> Analysis<G::Vertex> {
        let children = root_children(turn, turn.player(), rng);
        let mut searcher = Searcher::new(turn.player(), Meter::start(&self.budget));
        let forced = children.tail().is_empty();
        let deepest = (2..=self.max_depth.get())
            .filter_map(NonZeroU32::new)
            .try_fold(shallow(&children), |done, depth| {
                if forced || done.is_final() {
                    return Err(done);
                }
                searcher.root(&children, depth).map_err(|Exhausted| done)
            })
            .unwrap_or_else(|done| done);
        Analysis {
            nodes: searcher.meter.spent(),
            ..deepest
        }
    }
}

impl<V> Analysis<V> {
    /// Whether a deeper search would give the same value and move: the value is exact or
    /// decisive (see the module documentation).
    fn is_final(&self) -> bool {
        self.certainty == Certainty::Exact || self.value.is_decisive()
    }
}

/// Only the search without a clock is an [`Agent`]: under a node budget its choice is a function
/// of the turn and the seed, as the law of agents requires. Under a time budget it is not, so a
/// timed search is made through [`Search::analyse`] alone.
impl<G: Graph + Clone> Agent<G> for Search {
    fn choose(&self, turn: &Turn<'_, G>, rng: &mut SeededRng) -> G::Vertex {
        self.analyse(turn, rng).best
    }
}

/// Plain alpha-beta to `depth`, with no budget: the search [`Search`] makes at each depth.
pub fn alpha_beta<G: Graph + Clone>(
    turn: &Turn<'_, G>,
    depth: NonZeroU32,
    rng: &mut SeededRng,
) -> Analysis<G::Vertex> {
    let children = root_children(turn, turn.player(), rng);
    let mut searcher = Searcher::<Unclocked>::new(turn.player(), Meter::unlimited());
    // An unlimited meter is never exhausted; the search to depth 1 would stand in.
    searcher
        .root(&children, depth)
        .unwrap_or_else(|Exhausted| shallow(&children))
}

/// The search to depth 1, which plays no nodes: the root's moves are in order of their values as
/// leaves, so the first is the first best.
fn shallow<G: Graph + Clone>(children: &NonEmpty<Child<'_, G>>) -> Analysis<G::Vertex> {
    let head = children.head();
    Analysis {
        best: head.vertex,
        value: head.value,
        depth: NonZeroU32::MIN,
        certainty: if children.iter().all(|child| child.decided) {
            Certainty::Exact
        } else {
            Certainty::Estimated
        },
        nodes: 0,
    }
}

/// A move from a position, the game after it, how far that game is from the root, whether it is
/// decided for the root player, and its value as a leaf (exact if it is decided, the estimate
/// otherwise).
struct Child<'g, G: Graph> {
    vertex: G::Vertex,
    game: &'g Game<G>,
    ply: Ply,
    decided: bool,
    value: Value,
}

impl<G: Graph + Clone> Child<'_, G> {
    /// The player to move in the child's game, unless the game is over or decided for the root
    /// player: a position with no player is valued as a leaf, whatever the horizon.
    fn mover(&self) -> Option<Player> {
        match self.game.status() {
            Status::Over { .. } => None,
            Status::ToMove { .. } if self.decided => None,
            Status::ToMove { player, .. } => Some(*player),
        }
    }
}

impl<'g, G: Graph + Clone> Child<'g, G> {
    /// The move `vertex` to `game`, `ply` moves from the root of `root`, valued as a leaf.
    fn new(vertex: G::Vertex, game: &'g Game<G>, ply: Ply, root: Player) -> Self {
        let exact = exact(game, root);
        Self {
            vertex,
            game,
            ply,
            decided: exact.is_some(),
            value: Value::of(exact.unwrap_or_else(|| score(game, root)), ply),
        }
    }
}

/// The moves of `turn` in search order, valued as leaves for `root`: by estimate, best first for
/// the player to move (the greatest value for `root` if `root` is to move, the least otherwise),
/// ties broken by keys drawn from the generator, one per move.
fn root_children<'g, G: Graph + Clone>(
    turn: &'g Turn<'_, G>,
    root: Player,
    rng: &mut SeededRng,
) -> NonEmpty<Child<'g, G>> {
    let side = Side::of(turn.player(), root);
    turn.moves()
        .map(|(vertex, game)| (Child::new(*vertex, game, 1, root), rng.random::<u64>()))
        .sorted_by(|(a, a_tie), (b, b_tie)| side.order(a.value, b.value).then(a_tie.cmp(b_tie)))
        .map(|&(child, _)| child)
}

impl<G: Graph> Clone for Child<'_, G> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: Graph> Copy for Child<'_, G> {}

/// Whether the root player or another is to move at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// The root player: the greatest value is taken.
    Max,
    /// Another player: the least value is taken (the paranoid reduction).
    Min,
}

impl Side {
    fn of(player: Player, root: Player) -> Self {
        if player == root { Self::Max } else { Self::Min }
    }

    /// The value no child can be worse than, for this side.
    fn worst(self) -> Value {
        match self {
            Self::Max => Value::BOTTOM,
            Self::Min => Value::TOP,
        }
    }

    /// Whether `a` is strictly better than `b` for this side.
    fn prefers(self, a: Value, b: Value) -> bool {
        match self {
            Self::Max => a > b,
            Self::Min => a < b,
        }
    }

    /// The other side.
    fn opposite(self) -> Self {
        match self {
            Self::Max => Self::Min,
            Self::Min => Self::Max,
        }
    }

    /// The order in which this side searches its children: the best estimate first.
    fn order(self, a: Value, b: Value) -> Ordering {
        match self {
            Self::Max => b.cmp(&a),
            Self::Min => a.cmp(&b),
        }
    }
}

/// How far a search looks below a position: a value carried from each position to its children.
///
/// [`Search`] and [`alpha_beta`] count plies (`u32`, the moves still to search); the study of a
/// position counts the turns of its viewer ([`study`]).
pub(crate) trait Horizon: Copy {
    /// The horizon of the children of a position with this horizon, where `mover` is to move, in
    /// a search for `root`; `None` if the position lies on the horizon and is valued as a leaf.
    fn below(self, mover: Player, root: Player) -> Option<Self>;
}

/// Plies: a position is on the horizon when no ply is left.
impl Horizon for u32 {
    fn below(self, _: Player, _: Player) -> Option<Self> {
        self.checked_sub(1)
    }
}

/// What a search records of the line it expects below a position: nothing (`()`, for
/// [`Search`], at no cost), or its moves ([`study`]).
///
/// The line recorded at a position is that of its first child, in the search order, whose value
/// is the position's; it is the principal variation when that value lies strictly inside the
/// window, as it does for every position searched in the full window.
pub(crate) trait Trace<V>: Sized {
    /// The line below a leaf: no move.
    fn leaf() -> Self;
    /// The line through the move `vertex`, then `rest`.
    fn through(vertex: V, rest: Self) -> Self;
}

impl<V> Trace<V> for () {
    fn leaf() -> Self {}
    fn through(_: V, (): Self) -> Self {}
}

/// The values strictly between `alpha` and `beta`: those that can still change the value of the
/// root.
#[derive(Clone, Copy, Debug)]
struct Window {
    alpha: Value,
    beta: Value,
}

impl Window {
    const FULL: Self = Self {
        alpha: Value::BOTTOM,
        beta: Value::TOP,
    };

    /// The window after a child of a `side` node is found to be worth `value`.
    fn narrowed(self, side: Side, value: Value) -> Self {
        match side {
            Side::Max => Self {
                alpha: self.alpha.max(value),
                ..self
            },
            Side::Min => Self {
                beta: self.beta.min(value),
                ..self
            },
        }
    }

    /// Whether no value can lie strictly inside: the remaining children cannot matter.
    fn closed(self) -> bool {
        self.alpha >= self.beta
    }
}

/// The state of one search: the root player, the budget being spent, and whether the current
/// iteration has valued a position at the horizon.
struct Searcher<'c, C> {
    root: Player,
    meter: Meter<'c, C>,
    certainty: Certainty,
}

impl<'c, C: Clock> Searcher<'c, C> {
    fn new(root: Player, meter: Meter<'c, C>) -> Self {
        Self {
            root,
            meter,
            certainty: Certainty::Exact,
        }
    }

    /// Alpha-beta to `depth` from the root, whose moves are `children` in search order: the
    /// first move with the greatest value.
    fn root<G: Graph + Clone>(
        &mut self,
        children: &NonEmpty<Child<'_, G>>,
        depth: NonZeroU32,
    ) -> Result<Analysis<G::Vertex>, Exhausted> {
        self.certainty = Certainty::Exact;
        let (best, value) = self.best(children, depth.get() - 1)?;
        Ok(Analysis {
            best,
            value,
            depth,
            certainty: self.certainty,
            nodes: self.meter.spent(),
        })
    }

    /// Alpha-beta from the root, whose moves are `children` in search order, each searched with
    /// the horizon `below`: the first move with the greatest value, and that value.
    fn best<G: Graph + Clone, H: Horizon>(
        &mut self,
        children: &NonEmpty<Child<'_, G>>,
        below: H,
    ) -> Result<(G::Vertex, Value), Exhausted> {
        let head = children.head();
        let (value, ()) = self.value(*head, below, Window::FULL)?;
        children
            .tail()
            .iter()
            .try_fold((head.vertex, value), |(best, value), child| {
                // Only a value strictly greater than the best so far changes the choice.
                let window = Window {
                    alpha: value,
                    beta: Value::TOP,
                };
                let (found, ()) = self.value(*child, below, window)?;
                Ok(if found > value {
                    (child.vertex, found)
                } else {
                    (best, value)
                })
            })
    }

    /// The value of `child`'s game searched with the horizon `horizon` in `window`, and the line
    /// below it: fail-soft, so exact if strictly inside the window, and otherwise a bound beyond
    /// it on the same side.
    fn value<G: Graph + Clone, H: Horizon, T: Trace<G::Vertex>>(
        &mut self,
        child: Child<'_, G>,
        horizon: H,
        window: Window,
    ) -> Result<(Value, T), Exhausted> {
        let Some(player) = child.mover() else {
            return Ok((child.value, T::leaf()));
        };
        let Some(below) = horizon.below(player, self.root) else {
            self.certainty = Certainty::Estimated;
            return Ok((child.value, T::leaf()));
        };
        self.expand(child, Side::of(player, self.root), below, window)
    }

    /// The value for `side` of `child`'s game, in which someone is to move: the best for `side`
    /// of its children, each searched with the horizon `below`, in `window`; and the line below
    /// it. `side` is that of the player to move, except where the study asks for the other
    /// extreme of a position's children (its spread).
    fn expand<G: Graph + Clone, H: Horizon, T: Trace<G::Vertex>>(
        &mut self,
        child: Child<'_, G>,
        side: Side,
        below: H,
        window: Window,
    ) -> Result<(Value, T), Exhausted> {
        let moves = child.game.legal_moves().count();
        self.meter.spend(u64::try_from(moves).unwrap_or(u64::MAX))?;
        // A game in which someone is to move has a turn; the leaf value stands in otherwise.
        let Some(turn) = Turn::of(child.game) else {
            return Ok((child.value, T::leaf()));
        };
        let ply = child.ply.saturating_add(1);
        let children = turn
            .moves()
            .map(|(vertex, game)| Child::new(*vertex, game, ply, self.root))
            .sorted_by(|a, b| side.order(a.value, b.value));
        children
            .iter()
            .try_fold(
                (side.worst(), T::leaf(), window),
                |(best, line, window), &grandchild| {
                    if window.closed() {
                        return Ok((best, line, window));
                    }
                    let (found, below_line) = self.value(grandchild, below, window)?;
                    let window = window.narrowed(side, found);
                    Ok(if side.prefers(found, best) {
                        (found, T::through(grandchild.vertex, below_line), window)
                    } else {
                        (best, line, window)
                    })
                },
            )
            .map(|(best, line, _)| (best, line))
    }
}
