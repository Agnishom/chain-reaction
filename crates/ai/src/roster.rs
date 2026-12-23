//! Every agent, by name: what the match runner offers, and what the law of
//! [`Agent`] is checked on.

use chain_reaction_engine::graph::Graph;

use crate::agent::Agent;
use crate::greedy::Greedy;
use crate::random::Random;

/// A value with a name to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named<T> {
    /// The name.
    pub name: String,
    /// The value.
    pub value: T,
}

/// Every agent, with its default settings, under its name.
#[must_use]
pub fn roster<G: Graph + Clone + 'static>() -> Vec<Named<Box<dyn Agent<G>>>> {
    let named = |name: &str, value: Box<dyn Agent<G>>| Named {
        name: name.to_owned(),
        value,
    };
    vec![
        named("random", Box::new(Random)),
        named("greedy", Box::new(Greedy)),
    ]
}

/// The agent of the roster with the given name.
#[must_use]
pub fn by_name<G: Graph + Clone + 'static>(name: &str) -> Option<Named<Box<dyn Agent<G>>>> {
    roster().into_iter().find(|agent| agent.name == name)
}
