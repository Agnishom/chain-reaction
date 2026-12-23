//! Generators of setups, seats and random games, shared by the properties.

use chain_reaction_engine::game::longest_game;
use chain_reaction_protocol::grid::{Board, EndRule, Hole, Rules, Setup, Vertex, board_graph};
use chain_reaction_protocol::host::SeatChoice;
use chain_reaction_protocol::random::random_board;
use chain_reaction_protocol::record::Replica;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

/// The boards of a size: classic, hexagonal, or random (a grid with holes).
pub fn boards(rows: u32, cols: u32) -> impl Strategy<Value = Board> {
    prop_oneof![
        Just(Board::Classic),
        Just(Board::Hexagon),
        any::<u32>().prop_map(move |seed| random_board(rows, cols, seed).unwrap()),
    ]
}

/// The end rules allowed for `players` players on a board whose longest game has `longest`
/// moves.
pub fn end_rules(players: u32, longest: u32) -> impl Strategy<Value = EndRule> {
    let for_count = if players == 2 {
        EndRule::Misere
    } else {
        EndRule::OneOwner
    };
    prop_oneof![
        Just(EndRule::Elimination),
        Just(EndRule::MostChips),
        Just(for_count),
        (1..=longest).prop_map(|moves| EndRule::FixedHorizon { moves }),
    ]
}

/// The number of moves of the longest game on a board.
pub fn longest(rows: u32, cols: u32, board: &Board) -> u32 {
    u32::try_from(longest_game(&board_graph(rows, cols, board).unwrap())).unwrap()
}

/// Setups on small boards, of 2 to 4 rows and columns, of every kind, with 2 to 4 players and
/// every end rule allowed for them: games stay short, and every rule (captures, skips, endless
/// stabilizations, the ends of each rule) still shows.
pub fn setups() -> impl Strategy<Value = Setup> {
    (2u32..=4, 2u32..=4, 2u32..=4)
        .prop_flat_map(|(rows, cols, players)| (Just((rows, cols, players)), boards(rows, cols)))
        .prop_flat_map(|((rows, cols, players), board)| {
            let longest = longest(rows, cols, &board);
            end_rules(players, longest).prop_map(move |end_rule| Setup {
                rows,
                cols,
                players,
                board: board.clone(),
                end_rule,
            })
        })
}

/// The rules of [`setups`].
pub fn rules() -> impl Strategy<Value = Rules> {
    setups().prop_map(|setup| Rules::new(setup).unwrap())
}

/// Any setup, within the limits or not, of any board (holes anywhere) and end rule.
pub fn any_setups() -> impl Strategy<Value = Setup> {
    let board = prop_oneof![
        Just(Board::Classic),
        Just(Board::Hexagon),
        vec(any::<u32>().prop_map(Hole), 0..8).prop_map(Board::Holes),
        vec(0u32..16, 0..8).prop_map(|cells| Board::Holes(cells.into_iter().map(Hole).collect())),
    ];
    let end_rule = prop_oneof![
        Just(EndRule::Elimination),
        Just(EndRule::MostChips),
        Just(EndRule::OneOwner),
        Just(EndRule::Misere),
        any::<u32>().prop_map(|moves| EndRule::FixedHorizon { moves }),
        (0u32..64).prop_map(|moves| EndRule::FixedHorizon { moves }),
    ];
    (1u32..=13, 1u32..=13, 1u32..=7, board, end_rule).prop_map(
        |(rows, cols, players, board, end_rule)| Setup {
            rows,
            cols,
            players,
            board,
            end_rule,
        },
    )
}

/// A choice of seats per player, here or open.
pub fn seat_choices(players: usize) -> impl Strategy<Value = Vec<SeatChoice>> {
    vec(
        prop_oneof![Just(SeatChoice::Here), Just(SeatChoice::Open)],
        players,
    )
}

/// The choices of a random game: each move picks among the legal moves with the next index.
pub fn choices() -> impl Strategy<Value = Vec<Index>> {
    vec(any::<Index>(), 0..48)
}

/// The vertices at which the player to move may add a chip; none once the game is over.
pub fn legal(replica: &Replica) -> Vec<Vertex> {
    let rules = replica.rules();
    replica
        .game()
        .legal_moves()
        .map(|cell| rules.vertex(cell).unwrap())
        .collect()
}

/// The number of vertices.
pub fn vertex_count(rules: &Rules) -> u32 {
    u32::try_from(rules.cells().len()).unwrap()
}

/// The vertices at which the player to move may not add a chip, including a few that are not
/// vertices at all; every vertex once the game is over.
pub fn illegal(replica: &Replica) -> Vec<Vertex> {
    let legal = legal(replica);
    (0..vertex_count(replica.rules()) + 3)
        .map(Vertex)
        .filter(|vertex| !legal.contains(vertex))
        .collect()
}

/// The game reached by playing a legal move per choice, picked with it, until the choices run out
/// or the game is over.
pub fn random_game(rules: Rules, choices: &[Index]) -> Replica {
    choices.iter().fold(Replica::new(rules), |replica, choice| {
        let legal = legal(&replica);
        if legal.is_empty() {
            replica
        } else {
            replica.play(legal[choice.index(legal.len())]).unwrap()
        }
    })
}
