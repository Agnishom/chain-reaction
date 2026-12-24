//! The match runner: plays a tournament between agents on grids and prints its results.
//!
//! ```text
//! arena [--agents random,greedy,search] [--boards 3x3,5x5,9x6] [--players 2,3] [--seeds 16]
//!       [--first-seed 0] [--rule elimination] [--threads N] [--format table|csv|markdown]
//! arena --suite quick|full [--rule elimination] [--threads N] [--format table|csv|markdown]
//! ```
//!
//! Every option has the default shown; `--agents` defaults to every agent of the roster, and also
//! takes `search:N`, the search with a budget of `N` nodes per move. Each seat order of distinct
//! agents plays one game per seed, from `--first-seed` on, on every board with every number of
//! players. No list may name an agent, a board or a number of players twice.
//!
//! `--rule` is the end rule of every game: `elimination` (the default, as in the game),
//! `most-chips`, `one-owner` (for three or more players), `fixed-horizon:H` (the game ends after
//! `H` moves) or `misere` (for two players). A board and a number of players that the rule does
//! not allow play no game, and are reported on standard error; a run with no game left fails.
//!
//! `--format markdown` prints, before the table of every matchup, a summary: for two players, a
//! matrix of the games each agent won against each other; for more, each agent's share of the
//! wins in each matchup.
//!
//! `--suite` runs one of the named benchmark suites instead (see [`SUITES`]): `quick`, for
//! frequent runs, and `full`. A suite fixes the agents, the boards, the players and the seeds.
//!
//! The games are played on `--threads` threads (by default, as many as the machine runs at once).
//! The results do not depend on the number of threads: a game is a function of its fixture, and
//! the tally does not depend on the order of the games. The time taken goes to standard error.

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroUsize;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use chain_reaction_ai::agent::Agent;
use chain_reaction_ai::arena::{
    Excluded, Fixture, Matchup, OPENING, PlayError, Record, Tournament,
};
use chain_reaction_ai::roster::{Named, by_name, roster};
use chain_reaction_engine::game::{EndRule, SetupError};
use chain_reaction_engine::graph::{ConnectedGraph, Graph, Grid};
use chain_reaction_engine::player::Players;

const USAGE: &str = "usage: arena [--agents random,greedy,search,search:N] [--boards 3x3,5x5,9x6] \
                     [--players 2,3] [--seeds 16] [--first-seed 0] [--rule RULE] [--threads N] \
                     [--format table|csv|markdown]\n       \
                     arena --suite quick|full [--rule RULE] [--threads N] \
                     [--format table|csv|markdown]\n\
                     RULE: elimination (the default), most-chips, one-owner, fixed-horizon:H, misere";

/// A benchmark suite: a lineup of agents, played in parts, each part on some boards with some
/// numbers of players, with every seat order, on the seeds `0..seeds`.
struct Suite {
    name: &'static str,
    agents: &'static str,
    /// The parts, as `(boards, players)` in the syntax of `--boards` and `--players`.
    parts: &'static [(&'static str, &'static str)],
    seeds: u64,
}

/// The agents of the suites: the two baselines, and the search with a small and a medium budget.
const SUITE_AGENTS: &str = "random,greedy,search:1000,search:10000";

/// The parts of the suites: three sizes of board with two players, and the middle one with three.
const SUITE_PARTS: &[(&str, &str)] = &[("3x3,5x5,9x6", "2"), ("5x5", "3")];

/// The named benchmark suites. They differ only in their seeds: the quick suite's seeds are the
/// first of the full suite's, so its games are some of the full suite's games. A suite does not
/// fix the end rule: `--rule` applies to it as to any run.
///
/// The quick suite runs in under a minute in a release build on the owner's laptop
/// (aarch64-darwin); see `docs/algorithm-results.md`.
const SUITES: &[Suite] = &[
    Suite {
        name: "quick",
        agents: SUITE_AGENTS,
        parts: SUITE_PARTS,
        seeds: 4,
    },
    Suite {
        name: "full",
        agents: SUITE_AGENTS,
        parts: SUITE_PARTS,
        seeds: 64,
    },
];

/// Some boards and numbers of players, every board played with every number.
struct Part {
    boards: Vec<Named<ConnectedGraph<Grid>>>,
    player_counts: Vec<Players>,
}

/// How to print the results.
#[derive(Clone, Copy)]
enum Format {
    /// A table for a terminal.
    Table,
    /// Comma-separated values, one row per agent of each matchup.
    Csv,
    /// A Markdown table.
    Markdown,
}

/// The options of a run, parsed from the command line.
struct Options {
    /// The agents' names, each known to [`by_name`].
    agents: Vec<String>,
    parts: Vec<Part>,
    seeds: u64,
    first_seed: u64,
    rule: EndRule,
    threads: NonZeroUsize,
    format: Format,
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
    NoThreads,
    UnknownFormat(String),
    UnknownSuite(String),
    SuiteWith(String),
    Repeated(String),
    UnknownRule(String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(arg) => write!(f, "unknown option {arg}"),
            Self::MissingValue(option) => write!(f, "{option} needs a value"),
            Self::NotANumber(arg) => write!(f, "not a number: {arg}"),
            Self::UnknownAgent(name) => {
                let known: Vec<String> = roster::<Grid>().into_iter().map(|a| a.name).collect();
                write!(
                    f,
                    "unknown agent {name} (known: {}, search:N)",
                    known.join(", ")
                )
            }
            Self::NotAGrid(arg) => {
                write!(f, "not a grid of at least two cells, as ROWSxCOLS: {arg}")
            }
            Self::TooFewPlayers(arg) => write!(f, "a game needs at least two players: {arg}"),
            Self::TooFewAgents => write!(f, "a tournament needs at least two agents"),
            Self::NoThreads => write!(f, "--threads needs at least one thread"),
            Self::UnknownFormat(arg) => write!(f, "unknown format {arg} (table, csv or markdown)"),
            Self::UnknownSuite(arg) => {
                let known: Vec<&str> = SUITES.iter().map(|s| s.name).collect();
                write!(f, "unknown suite {arg} (known: {})", known.join(", "))
            }
            Self::SuiteWith(option) => write!(f, "--suite fixes {option}; leave it out"),
            Self::Repeated(item) => write!(f, "{item} is listed twice"),
            Self::UnknownRule(arg) => write!(
                f,
                "unknown end rule {arg} (elimination, most-chips, one-owner, fixed-horizon:H or \
                 misere)"
            ),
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

fn agent(name: &str) -> Result<String, ArgError> {
    by_name::<Grid>(name)
        .map(|agent| agent.name)
        .ok_or_else(|| ArgError::UnknownAgent(name.to_owned()))
}

/// The end rule named `arg`, in the syntax of [`rule_name`].
fn rule(arg: &str) -> Result<EndRule, ArgError> {
    let unknown = || ArgError::UnknownRule(arg.to_owned());
    match arg {
        "elimination" => Ok(EndRule::Elimination),
        "most-chips" => Ok(EndRule::MostChips),
        "one-owner" => Ok(EndRule::OneOwner),
        "misere" => Ok(EndRule::Misere),
        _ => {
            let moves = arg.strip_prefix("fixed-horizon:").ok_or_else(unknown)?;
            Ok(EndRule::FixedHorizon {
                moves: number(moves)?,
            })
        }
    }
}

/// The name of an end rule on the command line.
fn rule_name(rule: EndRule) -> String {
    match rule {
        EndRule::Elimination => "elimination".to_owned(),
        EndRule::MostChips => "most-chips".to_owned(),
        EndRule::OneOwner => "one-owner".to_owned(),
        EndRule::FixedHorizon { moves } => format!("fixed-horizon:{moves}"),
        EndRule::Misere => "misere".to_owned(),
    }
}

/// Why the end rule does not allow a game, in words.
fn not_allowed(error: SetupError) -> String {
    match error {
        SetupError::MisereNeedsTwoPlayers => "Misère is for two players".to_owned(),
        SetupError::OneOwnerNeedsThreePlayers => {
            "One owner is for three or more players".to_owned()
        }
        SetupError::HorizonOutOfRange { longest } => {
            format!("the horizon is beyond the longest game, {longest} moves")
        }
    }
}

fn format(arg: &str) -> Result<Format, ArgError> {
    match arg {
        "table" => Ok(Format::Table),
        "csv" => Ok(Format::Csv),
        "markdown" => Ok(Format::Markdown),
        _ => Err(ArgError::UnknownFormat(arg.to_owned())),
    }
}

/// The items of a comma-separated list, parsed by `item`, none of which `key` names twice: a
/// repeated item would play, and count, the same games twice.
fn list<T>(
    arg: &str,
    item: impl Fn(&str) -> Result<T, ArgError>,
    key: impl Fn(&T) -> String,
) -> Result<Vec<T>, ArgError> {
    let items = arg.split(',').map(item).collect::<Result<Vec<T>, _>>()?;
    items
        .iter()
        .map(&key)
        .try_fold(BTreeSet::new(), |mut seen, k| {
            if seen.insert(k.clone()) {
                Ok(seen)
            } else {
                Err(ArgError::Repeated(k))
            }
        })?;
    Ok(items)
}

fn agents(arg: &str) -> Result<Vec<String>, ArgError> {
    list(arg, agent, Clone::clone)
}

fn part(boards: &str, player_counts: &str) -> Result<Part, ArgError> {
    Ok(Part {
        boards: list(boards, grid, |board| board.name.clone())?,
        player_counts: list(player_counts, players, |players| {
            players.all().count().to_string()
        })?,
    })
}

/// The options that a suite fixes.
const FIXED_BY_SUITE: [&str; 5] = [
    "--agents",
    "--boards",
    "--players",
    "--seeds",
    "--first-seed",
];

fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, ArgError> {
    let mut agents = roster::<Grid>().into_iter().map(|a| a.name).collect();
    let (mut boards, mut player_counts) = ("3x3,5x5,9x6".to_owned(), "2,3".to_owned());
    let (mut seeds, mut first_seed) = (16, 0);
    let mut end_rule = EndRule::default();
    let mut threads = std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
    let mut output = Format::Table;
    let mut suite = None;
    let mut fixed = None;
    let mut args = args.into_iter();
    while let Some(option) = args.next() {
        if option == "--help" || option == "-h" {
            return Ok(Command::Help);
        }
        let value = args
            .next()
            .ok_or_else(|| ArgError::MissingValue(option.clone()))?;
        if FIXED_BY_SUITE.contains(&option.as_str()) {
            fixed = Some(option.clone());
        }
        match option.as_str() {
            "--agents" => agents = self::agents(&value)?,
            "--boards" => boards = value,
            "--players" => player_counts = value,
            "--seeds" => seeds = number(&value)?,
            "--first-seed" => first_seed = number(&value)?,
            "--rule" => end_rule = rule(&value)?,
            "--threads" => {
                threads = NonZeroUsize::new(number(&value)?).ok_or(ArgError::NoThreads)?;
            }
            "--format" => output = format(&value)?,
            "--suite" => {
                suite = Some(
                    SUITES
                        .iter()
                        .find(|s| s.name == value)
                        .ok_or(ArgError::UnknownSuite(value))?,
                );
            }
            _ => return Err(ArgError::UnknownOption(option)),
        }
    }
    let options = match (suite, fixed) {
        (Some(_), Some(option)) => return Err(ArgError::SuiteWith(option)),
        (Some(suite), None) => Options {
            agents: self::agents(suite.agents)?,
            parts: suite
                .parts
                .iter()
                .map(|&(boards, player_counts)| part(boards, player_counts))
                .collect::<Result<_, _>>()?,
            seeds: suite.seeds,
            first_seed: 0,
            rule: end_rule,
            threads,
            format: output,
        },
        (None, _) => Options {
            agents,
            parts: vec![part(&boards, &player_counts)?],
            seeds,
            first_seed,
            rule: end_rule,
            threads,
            format: output,
        },
    };
    if options.agents.len() < 2 {
        return Err(ArgError::TooFewAgents);
    }
    Ok(Command::Run(options))
}

type Vertex = <Grid as Graph>::Vertex;

/// Why a run could not be completed.
#[derive(Debug)]
enum RunError {
    /// A game could not be played.
    Play(PlayError<Vertex>),
    /// An agent's name, already checked, was not known after all.
    UnknownAgent(String),
    /// A thread playing games panicked.
    Thread,
    /// The end rule allows none of the games.
    NoGames,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Play(error) => write!(f, "a game could not be played: {error:?}"),
            Self::UnknownAgent(name) => write!(f, "unknown agent {name}"),
            Self::Thread => write!(f, "a thread playing games failed"),
            Self::NoGames => write!(f, "the end rule allows none of the games"),
        }
    }
}

/// Agents, each under its name.
type Agents = Vec<Named<Box<dyn Agent<Grid>>>>;

/// The agents of the given names, each built afresh.
fn lineup(names: &[String]) -> Result<Agents, RunError> {
    names
        .iter()
        .map(|name| by_name(name).ok_or_else(|| RunError::UnknownAgent(name.clone())))
        .collect()
}

/// Lends the agents as the tournament takes them.
fn borrowed(agents: &Agents) -> Vec<Named<&dyn Agent<Grid>>> {
    agents
        .iter()
        .map(|agent| Named {
            name: agent.name.clone(),
            value: agent.value.as_ref(),
        })
        .collect()
}

/// A game played: its index in the list of games, and its record.
type Played = (usize, Result<Record<Vertex>, PlayError<Vertex>>);

/// The tournament of one part, with the given end rule, agents and seeds.
fn tournament<'a>(
    part: &'a Part,
    end_rule: EndRule,
    lineup: &'a [Named<&'a dyn Agent<Grid>>],
    seeds: &std::ops::Range<u64>,
) -> Tournament<'a, Grid> {
    Tournament {
        boards: &part.boards,
        player_counts: &part.player_counts,
        end_rule,
        lineup,
        seeds: seeds.clone(),
    }
}

/// What a run produced: the matchups of every part, in order; the number of games; and the
/// boards and numbers of players that the end rule left out.
#[derive(Debug, PartialEq)]
struct Results {
    matchups: Vec<Matchup>,
    games: usize,
    excluded: Vec<Excluded>,
}

/// Plays every game of every part on `threads` threads, and tallies each part.
///
/// Each thread builds its own agents from their names, and takes the next game not yet taken.
/// The results do not depend on which thread plays which game, nor in what order.
fn run(options: &Options) -> Result<Results, RunError> {
    let seeds = options.first_seed..options.first_seed.saturating_add(options.seeds);
    let agents = lineup(&options.agents)?;
    let own = borrowed(&agents);
    let excluded: Vec<Excluded> = options
        .parts
        .iter()
        .flat_map(|part| tournament(part, options.rule, &own, &seeds).excluded())
        .collect();
    let games: Vec<(usize, Fixture)> = options
        .parts
        .iter()
        .enumerate()
        .flat_map(|(p, part)| {
            tournament(part, options.rule, &own, &seeds)
                .fixtures()
                .into_iter()
                .map(move |fixture| (p, fixture))
        })
        .collect();
    if games.is_empty() {
        return Err(RunError::NoGames);
    }
    let next = AtomicUsize::new(0);
    let played: Mutex<Vec<Played>> = Mutex::new(Vec::with_capacity(games.len()));
    let worker = || -> Result<(), RunError> {
        let agents = lineup(&options.agents)?;
        let lineup = borrowed(&agents);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some((p, fixture)) = games.get(i) else {
                return Ok(());
            };
            let record = options
                .parts
                .get(*p)
                .map_or(Err(PlayError::Inconsistent), |part| {
                    tournament(part, options.rule, &lineup, &seeds).play(fixture)
                });
            played
                .lock()
                .map_err(|_| RunError::Thread)?
                .push((i, record));
        }
    };
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..options.threads.get())
            .map(|_| scope.spawn(worker))
            .collect();
        handles
            .into_iter()
            .try_for_each(|handle| handle.join().map_err(|_| RunError::Thread)?)
    })?;
    let mut played = played.into_inner().map_err(|_| RunError::Thread)?;
    played.sort_unstable_by_key(|(i, _)| *i);
    let records = played
        .into_iter()
        .map(|(_, record)| record.map_err(RunError::Play))
        .collect::<Result<Vec<_>, _>>()?;
    if records.len() != games.len() {
        return Err(RunError::Thread);
    }
    let matchups = options
        .parts
        .iter()
        .enumerate()
        .flat_map(|(p, part)| {
            let part_games = games
                .iter()
                .zip(&records)
                .filter(move |((q, _), _)| *q == p)
                .map(|((_, fixture), record)| (fixture, record));
            tournament(part, options.rule, &own, &seeds).tally(part_games)
        })
        .collect();
    Ok(Results {
        matchups,
        games: games.len(),
        excluded,
    })
}

/// The 95% Wilson score interval of a proportion of `successes` out of `trials`, as fractions.
fn wilson(successes: u32, trials: u32) -> (f64, f64) {
    const Z: f64 = 1.96;
    let n = f64::from(trials);
    if trials == 0 {
        return (0.0, 1.0);
    }
    let p = f64::from(successes) / n;
    let z2 = Z * Z;
    let centre = (p + z2 / (2.0 * n)) / (1.0 + z2 / n);
    let half = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / (1.0 + z2 / n);
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

fn percent(fraction: f64) -> String {
    format!("{:.1}", 100.0 * fraction)
}

/// One agent's row of a matchup, as the cells of the table.
struct Row {
    board: String,
    players: String,
    agent: String,
    games: String,
    wins: String,
    draws: String,
    losses: String,
    win_rate: String,
    interval: String,
    first_seat: String,
    first_player: String,
    moves: String,
    distinct_games: String,
    distinct_openings: String,
}

/// The number of columns of the table.
const COLUMNS: usize = 14;

const HEADER: [&str; COLUMNS] = [
    "board",
    "players",
    "agent",
    "games",
    "wins",
    "draws",
    "losses",
    "win%",
    "95% interval",
    "wins moving 1st",
    "1st player win%",
    "mean moves",
    "distinct games",
    "distinct openings",
];

/// The rows of the matchups: one per agent of each matchup, with the matchup's own columns on its
/// first row only.
fn rows(matchups: &[Matchup]) -> Vec<Row> {
    matchups
        .iter()
        .flat_map(|m| {
            m.standings
                .iter()
                .zip(&m.first_seat)
                .enumerate()
                .map(move |(i, (s, first))| {
                    let t = s.value;
                    let (low, high) = wilson(t.wins, m.games);
                    let first_games = m.games / u32::try_from(m.players).unwrap_or(u32::MAX);
                    let shared = |cell: String| if i == 0 { cell } else { String::new() };
                    Row {
                        board: shared(m.board.clone()),
                        players: shared(m.players.to_string()),
                        agent: s.name.clone(),
                        games: m.games.to_string(),
                        wins: t.wins.to_string(),
                        draws: t.draws.to_string(),
                        losses: t.losses.to_string(),
                        win_rate: percent(f64::from(t.wins) / f64::from(m.games)),
                        interval: format!("{}–{}", percent(low), percent(high)),
                        first_seat: format!("{}/{first_games}", first.value.wins),
                        first_player: shared(percent(m.first_player_win_rate())),
                        moves: shared(format!("{:.1}", m.mean_length())),
                        distinct_games: shared(m.distinct_games.to_string()),
                        distinct_openings: shared(m.distinct_openings.to_string()),
                    }
                })
        })
        .collect()
}

impl Row {
    fn cells(&self) -> [&str; COLUMNS] {
        [
            &self.board,
            &self.players,
            &self.agent,
            &self.games,
            &self.wins,
            &self.draws,
            &self.losses,
            &self.win_rate,
            &self.interval,
            &self.first_seat,
            &self.first_player,
            &self.moves,
            &self.distinct_games,
            &self.distinct_openings,
        ]
    }
}

/// The results as a table for a terminal, the columns padded to their widest cell.
fn table(matchups: &[Matchup]) -> String {
    let rows = rows(matchups);
    let widths = rows
        .iter()
        .fold(HEADER.map(|h| h.chars().count()), |w, row| {
            let cells = row.cells();
            std::array::from_fn(|c| {
                let width = cells.get(c).map_or(0, |cell| cell.chars().count());
                w.get(c).map_or(width, |&w| w.max(width))
            })
        });
    let line = |cells: [&str; COLUMNS]| {
        cells
            .iter()
            .zip(widths)
            .enumerate()
            .map(|(c, (cell, width))| {
                let pad = " ".repeat(width.saturating_sub(cell.chars().count()));
                // The board and the agent are words, aligned left; the rest are numbers.
                if c == 0 || c == 2 {
                    format!("{cell}{pad}")
                } else {
                    format!("{pad}{cell}")
                }
            })
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_owned()
    };
    std::iter::once(line(HEADER))
        .chain(rows.iter().map(|row| line(row.cells())))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A row of a Markdown table.
fn markdown_line<S: AsRef<str>>(cells: &[S]) -> String {
    let cells: Vec<&str> = cells.iter().map(AsRef::as_ref).collect();
    format!("| {} |", cells.join(" | "))
}

/// The rule under a Markdown table's header, for `columns` columns: the first aligned left, the
/// others right.
fn markdown_rule(columns: usize) -> String {
    let aligns: Vec<&str> = (0..columns)
        .map(|c| if c == 0 { ":--" } else { "--:" })
        .collect();
    format!("|{}|", aligns.join("|"))
}

/// The results as Markdown: the end rule, the summary (see [`summary`]), then a table of every
/// matchup.
fn markdown(matchups: &[Matchup], names: &[String], end_rule: EndRule) -> String {
    let rule = format!(
        "|{}|",
        HEADER
            .iter()
            .enumerate()
            .map(|(c, _)| if c == 0 || c == 2 { ":--" } else { "--:" })
            .collect::<Vec<_>>()
            .join("|")
    );
    let table = [markdown_line(&HEADER), rule]
        .into_iter()
        .chain(rows(matchups).iter().map(|row| markdown_line(&row.cells())))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "**End rule:** `{}`.\n\n{}\n\n**Every matchup.** An opening is the first {OPENING} moves \
         of a game; games and openings are distinct when their seat orders or their moves \
         differ.\n\n{table}",
        rule_name(end_rule),
        summary(matchups, names)
    )
}

/// The summary of the results, as Markdown, for each board and number of players in the order of
/// the matchups: with two players, a matrix of the games that each agent (a row) won against each
/// other (a column); with more, each agent's share of the games won in each matchup. The agents
/// are in the order of `names`.
fn summary(matchups: &[Matchup], names: &[String]) -> String {
    let groups = matchups.iter().fold(Vec::new(), |mut groups, m| {
        let group = (m.board.as_str(), m.players);
        if !groups.contains(&group) {
            groups.push(group);
        }
        groups
    });
    groups
        .into_iter()
        .map(|(board, players)| {
            let group: Vec<&Matchup> = matchups
                .iter()
                .filter(|m| m.board == board && m.players == players)
                .collect();
            let plays = |m: &Matchup, name: &str| m.standings.iter().any(|s| s.name == name);
            let present: Vec<&str> = names
                .iter()
                .map(String::as_str)
                .filter(|&name| group.iter().any(|m| plays(m, name)))
                .collect();
            if players == 2 {
                pairs(board, &group, &present)
            } else {
                shares(board, players, &group, &present)
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The games of `matchup` that the agent `name` won, if it played in it.
fn wins(matchup: &Matchup, name: &str) -> Option<u32> {
    matchup
        .standings
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.value.wins)
}

/// The games that the agent `row` won against the agent `column`, in the matchup of the two
/// among `group`, if there is one.
fn wins_against(group: &[&Matchup], row: &str, column: &str) -> Option<u32> {
    group
        .iter()
        .filter(|_| row != column)
        .find_map(|m| wins(m, column).and(wins(m, row)))
}

/// The matrix of a board's 2-player matchups: the games the row's agent won against the
/// column's. In a tournament every pair plays the same number of games.
fn pairs(board: &str, group: &[&Matchup], present: &[&str]) -> String {
    let games = group.first().map_or(0, |m| m.games);
    let header: Vec<String> = std::iter::once(String::new())
        .chain(present.iter().map(|&name| name.to_owned()))
        .collect();
    let rows = present.iter().map(|&row| {
        let cells = present.iter().map(|&column| {
            wins_against(group, row, column).map_or_else(|| "–".to_owned(), |w| w.to_string())
        });
        markdown_line(
            &std::iter::once(format!("`{row}`"))
                .chain(cells)
                .collect::<Vec<_>>(),
        )
    });
    [
        format!("**{board}, 2 players:** the games, of {games} per pair, that the row's agent won against the column's."),
        String::new(),
        markdown_line(&header),
        markdown_rule(header.len()),
    ]
    .into_iter()
    .chain(rows)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The table of a board's matchups of three or more players: each agent's share of the games won,
/// and the first player's.
fn shares(board: &str, players: usize, group: &[&Matchup], present: &[&str]) -> String {
    let games = group.first().map_or(0, |m| m.games);
    let header: Vec<String> = std::iter::once("matchup".to_owned())
        .chain(present.iter().map(|&name| name.to_owned()))
        .chain(["1st player win%".to_owned()])
        .collect();
    let rows = group.iter().map(|m| {
        let matchup = m
            .standings
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let cells = present.iter().map(|&name| {
            wins(m, name).map_or_else(
                || "–".to_owned(),
                |w| format!("{}%", percent(f64::from(w) / f64::from(m.games))),
            )
        });
        markdown_line(
            &std::iter::once(matchup)
                .chain(cells)
                .chain([format!("{}%", percent(m.first_player_win_rate()))])
                .collect::<Vec<_>>(),
        )
    });
    [
        format!("**{board}, {players} players:** the share of the games, of {games} per matchup, that each agent won."),
        String::new(),
        markdown_line(&header),
        markdown_rule(header.len()),
    ]
    .into_iter()
    .chain(rows)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The results as comma-separated values: one row per agent of each matchup, every column filled.
/// No cell holds a comma or a quote.
fn csv(matchups: &[Matchup]) -> String {
    let header = "board,players,matchup,agent,games,wins,draws,losses,\
                  first_seat_games,first_seat_wins,first_player_wins,moves,\
                  distinct_games,distinct_openings";
    let rows = matchups.iter().flat_map(|m| {
        let matchup = m
            .standings
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        m.standings
            .iter()
            .zip(&m.first_seat)
            .map(move |(s, first)| {
                let t = s.value;
                let f = first.value;
                format!(
                    "{},{},{matchup},{},{},{},{},{},{},{},{},{},{},{}",
                    m.board,
                    m.players,
                    s.name,
                    m.games,
                    t.wins,
                    t.draws,
                    t.losses,
                    f.wins + f.draws + f.losses,
                    f.wins,
                    m.first_player_wins,
                    m.moves,
                    m.distinct_games,
                    m.distinct_openings
                )
            })
    });
    std::iter::once(header.to_owned())
        .chain(rows)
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
            let start = Instant::now();
            match run(&options) {
                Ok(Results {
                    matchups,
                    games,
                    excluded,
                }) => {
                    let output = match options.format {
                        Format::Table => table(&matchups),
                        Format::Csv => csv(&matchups),
                        Format::Markdown => markdown(&matchups, &options.agents, options.rule),
                    };
                    println!("{output}");
                    for e in excluded {
                        eprintln!(
                            "left out: {}, {} players ({})",
                            e.board,
                            e.players,
                            not_allowed(e.error)
                        );
                    }
                    eprintln!(
                        "{games} games under {} in {:.1}s on {} threads",
                        rule_name(options.rule),
                        start.elapsed().as_secs_f64(),
                        options.threads
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("the tournament failed: {error}");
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

#[cfg(test)]
mod tests {
    use super::{Command, SUITES, parse, run, wins_against};

    /// Every suite names known agents and valid boards and numbers of players.
    #[test]
    fn every_suite_parses() {
        for suite in SUITES {
            let args = ["--suite", suite.name].map(str::to_owned);
            assert!(matches!(parse(args), Ok(Command::Run(_))), "{}", suite.name);
        }
    }

    /// In the matrix of 2-player results, the games each agent of a pair won against the other,
    /// and the draws, add up to the games of the pair; no agent has a result against itself.
    #[test]
    fn the_matrix_accounts_for_every_game_of_a_pair() {
        let args = "--agents random,greedy,search:16 --boards 3x3 --players 2,3 --seeds 3";
        let Ok(Command::Run(options)) = parse(args.split(' ').map(str::to_owned)) else {
            panic!("the options parse");
        };
        let matchups = run(&options).unwrap().matchups;
        let pairs: Vec<_> = matchups.iter().filter(|m| m.players == 2).collect();
        assert_eq!(pairs.len(), 3);
        for m in &pairs {
            let [a, b] = [&m.standings[0], &m.standings[1]];
            let against = |row: &str, column: &str| wins_against(&pairs, row, column).unwrap();
            assert_eq!(
                against(&a.name, &b.name) + against(&b.name, &a.name) + a.value.draws,
                m.games
            );
            assert_eq!(against(&a.name, &b.name), a.value.wins);
            assert_eq!(wins_against(&pairs, &a.name, &a.name), None);
        }
    }

    /// The results of a run do not depend on the number of threads that play its games.
    #[test]
    fn threads_do_not_change_the_results() {
        let results = [1, 2, 5].map(|threads| {
            let args = format!(
                "--agents random,greedy,search:16 --boards 2x3,3x3 --players 2,3 --seeds 3 --threads {threads}"
            );
            let Ok(Command::Run(options)) = parse(args.split(' ').map(str::to_owned)) else {
                panic!("the options parse");
            };
            run(&options).unwrap()
        });
        assert_eq!(results[0], results[1]);
        assert_eq!(results[0], results[2]);
    }
}
