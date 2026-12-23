//! The plan: items and their dependencies, validated to form a directed acyclic graph.

use crate::error::Error;
use crate::note::{Item, Status};
use crate::slug::Slug;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// A set of items in which every dependency is an item of the set, and no item depends on itself,
/// directly or through others.
pub struct Plan {
    items: BTreeMap<Slug, Item>,
}

impl Plan {
    /// Validates `items` as a plan.
    pub fn new(items: Vec<Item>) -> Result<Self, Error> {
        let items: BTreeMap<Slug, Item> = items
            .into_iter()
            .map(|item| (item.id.clone(), item))
            .collect();
        let edges = |id: &Slug| {
            items
                .get(id)
                .map_or_else(Vec::new, |item| item.depends_on.clone())
        };
        if let Some((item, missing)) = items.values().find_map(|item| {
            item.depends_on
                .iter()
                .find(|dep| !items.contains_key(*dep))
                .map(|missing| (item, missing))
        }) {
            return Err(Error::UnknownItem(
                PathBuf::from(format!("items/{}.md", item.id)),
                missing.clone(),
            ));
        }
        match cyclic(items.keys(), edges) {
            Some(ids) => Err(Error::Cycle(ids)),
            None => Ok(Self { items }),
        }
    }

    /// The item with the given id.
    pub fn item(&self, id: &Slug) -> Option<&Item> {
        self.items.get(id)
    }

    /// Every item, ordered by id.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    /// The items `item` depends on.
    pub fn dependencies<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a Item> {
        item.depends_on.iter().filter_map(|id| self.item(id))
    }

    /// The items that depend on `item`.
    pub fn dependents<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a Item> {
        self.items()
            .filter(|other| other.depends_on.contains(&item.id))
    }

    /// The dependencies of `item` that are not done yet.
    pub fn waiting_for<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a Item> {
        self.dependencies(item)
            .filter(|dep| dep.status != Status::Done)
    }
}

/// The nodes that lie on a cycle or depend on one, if any; `edges` gives each node's successors.
///
/// Repeatedly removes the nodes whose successors have all been removed. In a finite graph this
/// removes every node exactly when the graph is acyclic.
fn cyclic<'a>(
    nodes: impl Iterator<Item = &'a Slug>,
    edges: impl Fn(&Slug) -> Vec<Slug>,
) -> Option<Vec<Slug>> {
    let mut remaining: BTreeSet<Slug> = nodes.cloned().collect();
    loop {
        let removable: Vec<Slug> = remaining
            .iter()
            .filter(|node| edges(node).iter().all(|next| !remaining.contains(next)))
            .cloned()
            .collect();
        if removable.is_empty() {
            break;
        }
        remaining.retain(|node| !removable.contains(node));
    }
    (!remaining.is_empty()).then(|| remaining.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::cyclic;
    use crate::slug::Slug;
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    fn node(i: usize) -> Slug {
        Slug::parse(&format!("n{i}")).expect("`n<digits>` is a slug")
    }

    /// The nodes `0..n`, with edges given as pairs, checked for cycles.
    fn cyclic_nodes(n: usize, edges: &[(usize, usize)]) -> Option<Vec<Slug>> {
        let successors: BTreeMap<Slug, Vec<Slug>> = (0..n)
            .map(|i| {
                let next = edges
                    .iter()
                    .filter(|(from, _)| *from == i)
                    .map(|(_, to)| node(*to))
                    .collect();
                (node(i), next)
            })
            .collect();
        let nodes: Vec<Slug> = (0..n).map(node).collect();
        cyclic(nodes.iter(), |id| {
            successors.get(id).cloned().unwrap_or_default()
        })
    }

    /// Edges `(from, to)` with `from > to`, which can never form a cycle.
    fn dag_edges(n: usize) -> impl Strategy<Value = Vec<(usize, usize)>> {
        prop::collection::vec((1..n, 0..n), 0..3 * n).prop_map(|pairs| {
            pairs
                .into_iter()
                .map(|(from, x)| (from, x % from))
                .collect()
        })
    }

    proptest! {
        #[test]
        fn dags_have_no_cycles(edges in dag_edges(10)) {
            prop_assert_eq!(cyclic_nodes(10, &edges), None);
        }

        /// A path from `top` down to `bottom`, closed by an edge back up, is reported.
        #[test]
        fn closing_a_path_makes_a_cycle(edges in dag_edges(10), top in 1usize..10) {
            let mut edges = edges;
            edges.extend((1..=top).map(|i| (i, i - 1)));
            edges.push((0, top));
            let cycle = cyclic_nodes(10, &edges);
            prop_assert!(cycle.is_some_and(|ids| (0..=top).all(|i| ids.contains(&node(i)))));
        }
    }
}
