//! The match runner: plays a tournament between agents on grids and prints a table of results.
//!
//! ```text
//! arena [--agents random,greedy,search] [--boards 3x3,5x5,9x6] [--players 2,3] [--seeds 16] [--first-seed 0]
//! ```
//!
//! Every option has the default shown; `--agents` defaults to every agent of the roster, and also
//! takes `search:N`, the search with a budget of `N` nodes per move. Each
//! seat order of distinct agents plays one game per seed, from `--first-seed` on.

use std::fmt;
use std::process::ExitCode;

use chain_reaction_ai::agent::Agent;
use chain_reaction_ai::arena::{Matchup, Tournament};
use chain_reaction_ai::roster::{Named, by_name, roster};
use chain_reaction_engine::graph::{ConnectedGraph, Grid};
use chain_reaction_engine::player::Players;

const USAGE: &str = "usage: arena [--agents random,greedy,search,search:N] [--boards 3x3,5x5,9x6] \
                     [--players 2,3] [--seeds 16] [--first-seed 0]";

/// The options of a run, parsed from the command line.
struct Options {
    agents: Vec<Named<Box<dyn Agent<Grid>>>>,
    boards: Vec<Named<ConnectedGraph<Grid>>>,
    player_counts: Vec<Players>,
    seeds: u64,
    first_seed: u64,
}

/// What the command line asked for.
enum Command {
    Help,
    Run(Options),
}

/// Why the command line could not be parsed.
#[derive(Debug)]
enum ArgError {
    UnknownOption(String),
    MissingValue(String),
    NotANumber(String),
    UnknownAgent(String),
    NotAGrid(String),
    TooFewPlayers(String),
    TooFewAgents,
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(arg) => write!(f, "unknown option {arg}"),
            Self::MissingValue(option) => write!(f, "{option} needs a value"),
            Self::NotANumber(arg) => write!(f, "not a number: {arg}"),
            Self::UnknownAgent(name) => {
                let known: Vec<String> = roster::<Grid>().into_iter().map(|a| a.name).collect();
                write!(f, "unknown agent {name} (known: {})", known.join(", "))
            }
            Self::NotAGrid(arg) => {
                write!(f, "not a grid of at least two cells, as ROWSxCOLS: {arg}")
            }
            Self::TooFewPlayers(arg) => write!(f, "a game needs at least two players: {arg}"),
            Self::TooFewAgents => write!(f, "a tournament needs at least two agents"),
        }
    }
}

fn number<T: std::str::FromStr>(arg: &str) -> Result<T, ArgError> {
    arg.parse()
        .map_err(|_| ArgError::NotANumber(arg.to_owned()))
}

fn grid(arg: &str) -> Result<Named<ConnectedGraph<Grid>>, ArgError> {
    let not_a_grid = || ArgError::NotAGrid(arg.to_owned());
    let (rows, cols) = arg
        .split_once('x')
        .or_else(|| arg.split_once('×'))
        .ok_or_else(not_a_grid)?;
    let (rows, cols) = (number(rows)?, number(cols)?);
    let graph = ConnectedGraph::new(Grid::new(rows, cols)).map_err(|_| not_a_grid())?;
    Ok(Named {
        name: format!("{rows}×{cols}"),
        value: graph,
    })
}

fn players(arg: &str) -> Result<Players, ArgError> {
    Players::new(number(arg)?).map_err(|_| ArgError::TooFewPlayers(arg.to_owned()))
}

fn list<T>(arg: &str, item: impl Fn(&str) -> Result<T, ArgError>) -> Result<Vec<T>, ArgError> {
    arg.split(',').map(item).collect()
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, ArgError> {
    let mut options = Options {
        agents: roster(),
        boards: list("3x3,5x5,9x6", grid)?,
        player_counts: list("2,3", players)?,
        seeds: 16,
        first_seed: 0,
    };
    let mut args = args.into_iter();
    while let Some(option) = args.next() {
        if option == "--help" || option == "-h" {
            return Ok(Command::Help);
        }
        let value = args
            .next()
            .ok_or_else(|| ArgError::MissingValue(option.clone()))?;
        match option.as_str() {
            "--agents" => {
                options.agents = list(&value, |name| {
                    by_name(name).ok_or_else(|| ArgError::UnknownAgent(name.to_owned()))
                })?;
            }
            "--boards" => options.boards = list(&value, grid)?,
            "--players" => options.player_counts = list(&value, players)?,
            "--seeds" => options.seeds = number(&value)?,
            "--first-seed" => options.first_seed = number(&value)?,
            _ => return Err(ArgError::UnknownOption(option)),
        }
    }
    if options.agents.len() < 2 {
        return Err(ArgError::TooFewAgents);
    }
    Ok(Command::Run(options))
}

/// The results as a table: one row per agent of each matchup, with the matchup's own columns on
/// its first row.
fn table(matchups: &[Matchup]) -> String {
    let header = format!(
        "{:<7} {:>7}  {:<10} {:>6} {:>6} {:>6} {:>6} {:>7}  {:>9} {:>8}",
        "board",
        "players",
        "agent",
        "games",
        "wins",
        "draws",
        "losses",
        "win%",
        "1st win%",
        "moves"
    );
    let rows = matchups.iter().flat_map(|m| {
        m.standings.iter().enumerate().map(move |(i, s)| {
            let t = s.value;
            let win_rate = 100.0 * f64::from(t.wins) / f64::from(m.games);
            let (board, players, first, length) = if i == 0 {
                (
                    m.board.clone(),
                    m.players.to_string(),
                    format!("{:.1}%", 100.0 * m.first_player_win_rate()),
                    format!("{:.1}", m.mean_length()),
                )
            } else {
                (String::new(), String::new(), String::new(), String::new())
            };
            format!(
                "{board:<7} {players:>7}  {:<10} {:>6} {:>6} {:>6} {:>6} {:>6.1}%  {first:>9} {length:>8}",
                s.name, m.games, t.wins, t.draws, t.losses, win_rate
            )
        })
    });
    std::iter::once(header)
        .chain(rows)
        .map(|row| row.trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() -> ExitCode {
    match parse(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Run(options)) => {
            let lineup: Vec<Named<&dyn Agent<Grid>>> = options
                .agents
                .iter()
                .map(|agent| Named {
                    name: agent.name.clone(),
                    value: agent.value.as_ref(),
                })
                .collect();
            let tournament = Tournament {
                boards: &options.boards,
                player_counts: &options.player_counts,
                lineup: &lineup,
                seeds: options.first_seed..options.first_seed.saturating_add(options.seeds),
            };
            match tournament.run() {
                Ok(matchups) => {
                    println!("{}", table(&matchups));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("the tournament failed: {error:?}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
