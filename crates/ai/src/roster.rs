//! Every agent, by name: what the match runner offers, and what the law of
//! [`Agent`] is checked on.

use chain_reaction_engine::graph::Graph;

use crate::agent::Agent;
use crate::greedy::Greedy;
use crate::random::Random;
use crate::search::Search;

/// A value with a name to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named<T> {
    /// The name.
    pub name: String,
    /// The value.
    pub value: T,
}

/// The node budget of the roster's search: from about 4 ms a move early in a 9×6 game to about
/// 60 ms late in it, natively (the `search_speed` example measures the rate; see
/// `docs/algorithm-results.md`).
pub const SEARCH_NODES: u64 = 10_000;

/// Every agent, with its default settings, under its name.
///
/// [`by_name`] also knows `search:N`, the search with a budget of `N` nodes.
#[must_use]
pub fn roster<G: Graph + Clone + 'static>() -> Vec<Named<Box<dyn Agent<G>>>> {
    let named = |name: &str, value: Box<dyn Agent<G>>| Named {
        name: name.to_owned(),
        value,
    };
    vec![
        named("random", Box::new(Random)),
        named("greedy", Box::new(Greedy)),
        named("search", Box::new(Search::with_nodes(SEARCH_NODES))),
    ]
}

/// The agent of the roster with the given name, or, for `search:N`, the search with a budget of
/// `N` nodes.
#[must_use]
pub fn by_name<G: Graph + Clone + 'static>(name: &str) -> Option<Named<Box<dyn Agent<G>>>> {
    let budgeted = || {
        let nodes = name.strip_prefix("search:")?.parse().ok()?;
        Some(Named {
            name: name.to_owned(),
            value: Box::new(Search::with_nodes(nodes)) as Box<dyn Agent<G>>,
        })
    };
    roster()
        .into_iter()
        .find(|agent| agent.name == name)
        .or_else(budgeted)
}
