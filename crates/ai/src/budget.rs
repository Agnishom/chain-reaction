//! What a search may spend: a number of nodes, or a span of time on a clock.
//!
//! A *node* is one move the search plays through the engine. A node budget is deterministic, so
//! tests and benchmarks repeat; a time budget suits the browser, and its results depend on the
//! machine. Time comes from a [`Clock`], passed in explicitly, so that the crate stays pure and
//! the browser can supply its own (`performance.now()` in a Web Worker).

use std::time::Duration;

/// A source of time.
///
/// **Law:** [`Clock::elapsed`] never decreases from one call to the next.
pub trait Clock {
    /// The time elapsed since some fixed origin of this clock.
    fn elapsed(&self) -> Duration;
}

/// A clock borrowed: so that one clock can measure several searches, as a deadline shared by
/// them does.
impl<C: Clock + ?Sized> Clock for &C {
    fn elapsed(&self) -> Duration {
        (**self).elapsed()
    }
}

/// No clock at all: a type with no values. A budget over it can only count nodes, since its time
/// variant cannot be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unclocked {}

impl Clock for Unclocked {
    fn elapsed(&self) -> Duration {
        match *self {}
    }
}

/// The operating system's monotonic clock, from the moment it was made. Not available on
/// `wasm32-unknown-unknown`, which has no clock of its own.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
#[derive(Clone, Copy, Debug)]
pub struct SystemClock {
    origin: std::time::Instant,
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
impl SystemClock {
    /// A clock started now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: std::time::Instant::now(),
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
impl Clock for SystemClock {
    fn elapsed(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// What one search may spend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget<C = Unclocked> {
    /// At most this many nodes. Deterministic.
    Nodes(u64),
    /// No new node is played once `limit` has passed on `clock` since the search started. The
    /// search may overrun by the cost of one expansion; the move chosen depends on the machine.
    Time {
        /// How long the search may take.
        limit: Duration,
        /// The clock it is measured on.
        clock: C,
    },
}

/// The budget ran out before the search completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exhausted;

/// The limit a search runs against.
#[derive(Clone, Copy, Debug)]
enum Limit<'c, C> {
    /// At most this many nodes.
    Nodes(u64),
    /// No node once `clock` reads `at` or later.
    Deadline { clock: &'c C, at: Duration },
    /// No limit: a search to a fixed depth.
    Unlimited,
}

/// A budget being spent by one search: the nodes played so far, and the limit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Meter<'c, C> {
    spent: u64,
    limit: Limit<'c, C>,
}

impl<'c, C: Clock> Meter<'c, C> {
    /// The meter of a search that starts now, under `budget`.
    pub(crate) fn start(budget: &'c Budget<C>) -> Self {
        let limit = match budget {
            Budget::Nodes(nodes) => Limit::Nodes(*nodes),
            Budget::Time { limit, clock } => Limit::Deadline {
                clock,
                at: clock.elapsed().saturating_add(*limit),
            },
        };
        Self { spent: 0, limit }
    }
}

impl<C: Clock> Meter<'_, C> {
    /// The meter of a search with no limit.
    pub(crate) fn unlimited() -> Self {
        Self {
            spent: 0,
            limit: Limit::Unlimited,
        }
    }

    /// Spends `nodes` nodes, about to be played, if the budget allows all of them; otherwise
    /// spends nothing.
    ///
    /// Postcondition: under [`Budget::Nodes`]`(n)`, the nodes spent never exceed `n`.
    pub(crate) fn spend(&mut self, nodes: u64) -> Result<(), Exhausted> {
        let spent = self.spent.saturating_add(nodes);
        let within = match self.limit {
            Limit::Nodes(limit) => spent <= limit,
            Limit::Deadline { clock, at } => clock.elapsed() < at,
            Limit::Unlimited => true,
        };
        if within {
            self.spent = spent;
            Ok(())
        } else {
            Err(Exhausted)
        }
    }

    /// The nodes spent so far.
    pub(crate) fn spent(&self) -> u64 {
        self.spent
    }
}
