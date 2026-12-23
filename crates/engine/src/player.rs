//! The players of a game and their turn order.

/// The number of players in a game: at least two. Only [`Players::new`] creates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Players(u8);

/// One of the players of a game, numbered from 0 in turn order. Only [`Players`] creates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Player(u8);

/// Why a number of players is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayersError {
    /// A game needs at least two players.
    TooFew,
}

impl Players {
    /// The fewest players a game can have.
    const MIN: u8 = 2;

    /// A game of `count` players.
    ///
    /// # Errors
    ///
    /// If `count` is less than two.
    pub fn new(count: u8) -> Result<Self, PlayersError> {
        if count < Self::MIN {
            Err(PlayersError::TooFew)
        } else {
            Ok(Self(count))
        }
    }

    /// The player who moves first.
    #[must_use]
    pub fn first(self) -> Player {
        Player(0)
    }

    /// Every player, in turn order.
    pub fn all(self) -> impl Iterator<Item = Player> + Clone {
        (0..self.0).map(Player)
    }

    /// The player after `player` in turn order: the next one, or the first after the last.
    #[must_use]
    pub fn next(self, player: Player) -> Player {
        player
            .0
            .checked_add(1)
            .filter(|&index| index < self.0)
            .map_or(self.first(), Player)
    }

    /// Every player in turn order starting after `player`: the others, then `player` itself.
    pub fn after(self, player: Player) -> impl Iterator<Item = Player> {
        self.all()
            .cycle()
            .skip(usize::from(player.0) + 1)
            .take(usize::from(self.0))
    }
}

impl Player {
    /// The player's number in turn order, from 0.
    #[must_use]
    pub fn index(self) -> u8 {
        self.0
    }
}
