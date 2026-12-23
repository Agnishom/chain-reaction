//! Boards: a configuration of chips together with the owner of each nonempty vertex.
//!
//! Two typestates mark the points of a move at which the board is known to have a shape:
//! [`Stable`] (no vertex is unstable, so a player may add a chip) and [`Placed`] (a chip has just
//! been added to a stable board, and the board must now be stabilized).

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use crate::graph::{ConnectedGraph, Graph};
use crate::player::Player;

/// The chips on a nonempty vertex, all of one owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stack {
    /// The player whose chips these are.
    pub owner: Player,
    /// How many chips there are: at least one.
    pub chips: NonZeroUsize,
}

/// What a vertex holds. An empty vertex has no owner, and an owned one has at least one chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// No chips.
    Empty,
    /// Some chips, all of one owner.
    Owned(Stack),
}

/// A configuration of chips with owners: the chips on each vertex, and who owns them.
///
/// A board does not know its graph; the vertices it does not hold chips on are empty. Equality,
/// order and hashing compare the contents of every vertex.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Board<V> {
    /// The nonempty vertices.
    stacks: BTreeMap<V, Stack>,
}

impl<V: Copy + Ord> Board<V> {
    /// The board with no chips.
    pub(crate) fn empty() -> Self {
        Self {
            stacks: BTreeMap::new(),
        }
    }

    /// The board with the given stacks; vertices not listed are empty.
    pub(crate) fn from_stacks(stacks: impl IntoIterator<Item = (V, Stack)>) -> Self {
        Self {
            stacks: stacks.into_iter().collect(),
        }
    }

    /// What `v` holds.
    #[must_use]
    pub fn content(&self, v: V) -> Content {
        self.stacks
            .get(&v)
            .map_or(Content::Empty, |&s| Content::Owned(s))
    }

    /// The stack on `v`, if `v` is not empty.
    pub(crate) fn stack(&self, v: V) -> Option<Stack> {
        self.stacks.get(&v).copied()
    }

    /// The nonempty vertices and their stacks, in the order of vertices.
    pub fn stacks(&self) -> impl Iterator<Item = (V, Stack)> + '_ {
        self.stacks.iter().map(|(&v, &s)| (v, s))
    }

    /// The number of chips on the board.
    #[must_use]
    pub fn total(&self) -> usize {
        self.stacks.values().map(|s| s.chips.get()).sum()
    }

    /// The number of chips `player` owns.
    #[must_use]
    pub fn chips_of(&self, player: Player) -> usize {
        self.stacks
            .values()
            .filter(|s| s.owner == player)
            .map(|s| s.chips.get())
            .sum()
    }
}

impl<V: Copy + Ord> Board<V> {
    /// Whether some vertex is unstable, that is, holds at least its degree in chips.
    pub(crate) fn stability<G: Graph<Vertex = V>>(self, graph: &G) -> Stability<V> {
        // `checked_sub` succeeds exactly on the unstable vertices, and gives what they keep.
        let firing: BTreeMap<V, Option<Stack>> = self
            .stacks()
            .filter_map(|(v, stack)| {
                let rest = stack.chips.get().checked_sub(graph.degree(v))?;
                Some((
                    v,
                    NonZeroUsize::new(rest).map(|chips| Stack { chips, ..stack }),
                ))
            })
            .collect();
        if firing.is_empty() {
            Stability::Stable(Stable(self))
        } else {
            Stability::Unstable(Unstable {
                board: self,
                firing,
            })
        }
    }
}

/// Whether a board is stable.
pub(crate) enum Stability<V> {
    /// No vertex is unstable.
    Stable(Stable<V>),
    /// Some vertex is unstable.
    Unstable(Unstable<V>),
}

/// A board on which some vertex is unstable, with the unstable vertices.
pub(crate) struct Unstable<V> {
    board: Board<V>,
    /// The unstable vertices (at least one), each with what it keeps when it fires: its chips
    /// less its degree, if any are left, of the same owner.
    firing: BTreeMap<V, Option<Stack>>,
}

impl<V> Unstable<V> {
    /// The board.
    pub(crate) fn board(&self) -> &Board<V> {
        &self.board
    }

    /// The unstable vertices, each with what it keeps when it fires.
    pub(crate) fn firing(&self) -> &BTreeMap<V, Option<Stack>> {
        &self.firing
    }
}

/// A board on which no vertex is unstable: every vertex holds fewer chips than its degree.
///
/// Only the start of a game and a stabilization that ends create one. A stable board is stable
/// for the graph of the game it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stable<V>(Board<V>);

impl<V> Stable<V> {
    /// The board.
    #[must_use]
    pub fn board(&self) -> &Board<V> {
        &self.0
    }
}

/// Why a player may not add a chip at a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddChipError {
    /// The vertex is not a vertex of the graph.
    NotAVertex,
    /// The vertex holds chips of another player.
    OccupiedByOther {
        /// The other player.
        owner: Player,
    },
}

impl<V: Copy + Ord> Stable<V> {
    /// The board with no chips, which is stable on a [`ConnectedGraph`]: every vertex has degree
    /// at least one.
    pub(crate) fn empty() -> Self {
        Self(Board::empty())
    }

    /// Whether `player` may add a chip at `v`, a vertex of the graph: whether `v` is empty or
    /// `player`'s.
    fn may_add(&self, player: Player, v: V) -> bool {
        match self.0.content(v) {
            Content::Empty => true,
            Content::Owned(stack) => stack.owner == player,
        }
    }

    /// The vertices at which `player` may add a chip, in the order of vertices.
    pub(crate) fn legal_moves<'a, G: Graph<Vertex = V>>(
        &'a self,
        graph: &'a ConnectedGraph<G>,
        player: Player,
    ) -> impl Iterator<Item = V> + 'a {
        graph.vertices().filter(move |&v| self.may_add(player, v))
    }

    /// `player` adds a chip at `v`.
    ///
    /// The count saturates at `usize::MAX` chips, which no game reaches: a game has at most
    /// `2m − n + 1` moves (see [`crate::game`]).
    pub(crate) fn add_chip<G: Graph<Vertex = V>>(
        &self,
        graph: &ConnectedGraph<G>,
        player: Player,
        v: V,
    ) -> Result<Placed<V>, AddChipError> {
        if !graph.contains(v) {
            return Err(AddChipError::NotAVertex);
        }
        let chips = match self.0.content(v) {
            Content::Empty => NonZeroUsize::MIN,
            Content::Owned(stack) if stack.owner == player => stack.chips.saturating_add(1),
            Content::Owned(stack) => {
                return Err(AddChipError::OccupiedByOther { owner: stack.owner });
            }
        };
        let stack = Stack {
            owner: player,
            chips,
        };
        Ok(Placed {
            mover: player,
            vertex: v,
            board: Board::from_stacks(self.0.stacks().filter(|&(u, _)| u != v).chain([(v, stack)])),
        })
    }
}

/// The board just after a player added a chip to a stable board, before stabilizing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed<V> {
    mover: Player,
    vertex: V,
    board: Board<V>,
}

impl<V> Placed<V> {
    /// The player who added the chip.
    #[must_use]
    pub fn mover(&self) -> Player {
        self.mover
    }

    /// The vertex at which the chip was added.
    #[must_use]
    pub fn vertex(&self) -> &V {
        &self.vertex
    }

    /// The board with the chip added.
    #[must_use]
    pub fn board(&self) -> &Board<V> {
        &self.board
    }
}
