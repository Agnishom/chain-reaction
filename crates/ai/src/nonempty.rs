//! Nonempty sequences, and uniformly random choices from them.
//!
//! A choice from a nonempty sequence always exists, so the choices here are total: they return an
//! element, not an `Option`.

use rand::RngExt;

use crate::agent::SeededRng;

/// A sequence with at least one element: a first element and the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> NonEmpty<T> {
    /// The elements of `items` in order, if there is at least one.
    pub fn new(items: impl IntoIterator<Item = T>) -> Option<Self> {
        let mut items = items.into_iter();
        items.next().map(|first| Self {
            first,
            rest: items.collect(),
        })
    }

    /// The elements, in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    /// An element chosen uniformly at random.
    pub fn choose(&self, rng: &mut SeededRng) -> &T {
        self.choose_max_by_key(|_| (), rng)
    }

    /// An element chosen uniformly at random among those with the greatest key.
    ///
    /// One pass of reservoir sampling: the elements are visited in order, keeping the greatest key
    /// seen and one element with it; the `k`-th element seen with that key replaces the kept one
    /// with probability `1/k`, so each of the `n` elements with the greatest key is kept with
    /// probability `1/n`. The random draws, and so the choice for a given seed, depend only on
    /// the keys in order.
    pub fn choose_max_by_key<K: Ord>(&self, key: impl Fn(&T) -> K, rng: &mut SeededRng) -> &T {
        let start = (key(&self.first), &self.first, 1_usize);
        let (_, kept, _) = self.rest.iter().fold(start, |(best, kept, ties), item| {
            let k = key(item);
            match k.cmp(&best) {
                std::cmp::Ordering::Greater => (k, item, 1),
                std::cmp::Ordering::Equal => {
                    let ties = ties + 1;
                    let item = if rng.random_range(0..ties) == 0 {
                        item
                    } else {
                        kept
                    };
                    (best, item, ties)
                }
                std::cmp::Ordering::Less => (best, kept, ties),
            }
        });
        kept
    }
}
