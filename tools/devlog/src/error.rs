//! Everything that can go wrong.

use crate::slug::Slug;
use std::fmt::{self, Display};
use std::io;
use std::path::PathBuf;

/// An error, with the file it concerns where there is one.
pub enum Error {
    Usage,
    Io(PathBuf, io::Error),
    NoFrontMatter(PathBuf),
    Toml(PathBuf, Box<toml::de::Error>),
    NotADate(PathBuf),
    BadSlug(PathBuf, String),
    UnknownItem(PathBuf, Slug),
    /// An item queued although it is done or dropped.
    ClosedItemQueued(PathBuf, Slug),
    /// An item listed twice in the same queue.
    DuplicateInQueue(PathBuf, Slug),
    /// Items that lie on a dependency cycle, or depend on one.
    Cycle(Vec<Slug>),
    Stale(PathBuf),
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => write!(f, "usage: devlog-index [--check] DEVLOG_DIR"),
            Self::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Self::NoFrontMatter(path) => {
                write!(f, "{}: no front matter between `+++` lines", path.display())
            }
            Self::Toml(path, e) => write!(f, "{}: {e}", path.display()),
            Self::NotADate(path) => write!(f, "{}: `date` must be a plain date", path.display()),
            Self::BadSlug(path, s) => write!(
                f,
                "{}: `{s}` must be lowercase letters, digits and hyphens",
                path.display()
            ),
            Self::UnknownItem(path, id) => {
                write!(f, "{}: no item `{id}` in items/", path.display())
            }
            Self::ClosedItemQueued(path, id) => write!(
                f,
                "{}: `{id}` is done or dropped; take it off the queue",
                path.display()
            ),
            Self::DuplicateInQueue(path, id) => {
                write!(f, "{}: `{id}` is queued twice", path.display())
            }
            Self::Cycle(ids) => {
                let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
                write!(
                    f,
                    "items on or after a dependency cycle: {}",
                    ids.join(", ")
                )
            }
            Self::Stale(path) => write!(
                f,
                "{} is out of date: run `nix run .#devlog-index`",
                path.display()
            ),
        }
    }
}
