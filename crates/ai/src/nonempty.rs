//! Nonempty sequences, and uniformly random choices from them.
//!
//! A choice from a nonempty sequence always exists, so the choices here are total: they return an
//! element, not an `Option`.

use std::cmp::Ordering;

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

    /// The sequence of one element.
    pub fn singleton(first: T) -> Self {
        Self {
            first,
            rest: Vec::new(),
        }
    }

    /// The elements, in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    /// The first element.
    pub fn head(&self) -> &T {
        &self.first
    }

    /// The elements after the first, in order.
    pub fn tail(&self) -> &[T] {
        &self.rest
    }

    /// The elements, each mapped by `f`, in order.
    pub fn map<'a, U>(&'a self, mut f: impl FnMut(&'a T) -> U) -> NonEmpty<U> {
        NonEmpty {
            first: f(&self.first),
            rest: self.rest.iter().map(f).collect(),
        }
    }

    /// The elements, each consumed by `f`, in order.
    pub fn into_map<U>(self, mut f: impl FnMut(T) -> U) -> NonEmpty<U> {
        NonEmpty {
            first: f(self.first),
            rest: self.rest.into_iter().map(f).collect(),
        }
    }

    /// The elements in runs of consecutive elements that are `same` as the first of their run,
    /// in order: Haskell's `groupBy`. Concatenated, the runs are the elements.
    #[must_use]
    pub fn grouped_by(self, same: impl Fn(&T, &T) -> bool) -> NonEmpty<NonEmpty<T>> {
        let Self { first, rest } = self;
        rest.into_iter().fold(
            NonEmpty::singleton(Self::singleton(first)),
            |mut runs, item| {
                let last = runs.rest.last_mut().unwrap_or(&mut runs.first);
                if same(&last.first, &item) {
                    last.rest.push(item);
                } else {
                    runs.rest.push(Self::singleton(item));
                }
                runs
            },
        )
    }

    /// The elements, each mapped by `f`, in order; or the first error `f` returns, after which
    /// `f` is not called again.
    ///
    /// # Errors
    ///
    /// The first error of `f`.
    pub fn try_map<'a, U, E>(
        &'a self,
        mut f: impl FnMut(&'a T) -> Result<U, E>,
    ) -> Result<NonEmpty<U>, E> {
        Ok(NonEmpty {
            first: f(&self.first)?,
            rest: self.rest.iter().map(f).collect::<Result<_, _>>()?,
        })
    }

    /// The elements sorted by `compare`; the sort is stable, so equal elements keep their order.
    #[must_use]
    pub fn sorted_by(self, mut compare: impl FnMut(&T, &T) -> Ordering) -> Self {
        let Self { first, mut rest } = self;
        rest.sort_by(&mut compare);
        // `first` came before every other element, so it goes after those less than it and
        // before those equal to it.
        let at = rest.partition_point(|x| compare(x, &first) == Ordering::Less);
        let greater = rest.split_off(at);
        let mut lesser = rest.into_iter();
        match lesser.next() {
            None => Self {
                first,
                rest: greater,
            },
            Some(least) => Self {
                first: least,
                rest: lesser.chain([first]).chain(greater).collect(),
            },
        }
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
                Ordering::Greater => (k, item, 1),
                Ordering::Equal => {
                    let ties = ties + 1;
                    let item = if rng.random_range(0..ties) == 0 {
                        item
                    } else {
                        kept
                    };
                    (best, item, ties)
                }
                Ordering::Less => (best, kept, ties),
            }
        });
        kept
    }
}
