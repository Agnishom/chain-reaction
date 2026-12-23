//! Reading and validating the devlog's notes: entries and items.

use crate::error::Error;
use crate::plan::Plan;
use crate::slug::Slug;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::fmt::{self, Display};
use std::fs;
use std::path::{Path, PathBuf};

/// A calendar date. Field order makes the derived ordering chronological.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A devlog entry: a record of what happened.
pub struct Entry {
    /// The file name, relative to `entries/`.
    pub file: String,
    pub title: String,
    pub date: Date,
    pub tags: Vec<Slug>,
    /// The plan items the entry is about; each exists.
    pub items: Vec<Slug>,
}

/// What kind of work an item is.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Something a user can do: a goal of the project.
    Feature,
    /// A thin, end-to-end increment towards features.
    Slice,
    /// A piece of work that is not itself visible to users.
    Task,
    /// A question to be answered, often by the owner.
    Question,
    /// A statement to be proved in Lean.
    Theorem,
}

impl Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Feature => "feature",
            Self::Slice => "slice",
            Self::Task => "task",
            Self::Question => "question",
            Self::Theorem => "theorem",
        })
    }
}

/// Where an item stands.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Active,
    Done,
    Dropped,
}

impl Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Open => "open",
            Self::Active => "active",
            Self::Done => "done",
            Self::Dropped => "dropped",
        })
    }
}

/// A plan item: a unit of planned work. Its id is its file name without `.md`.
pub struct Item {
    pub id: Slug,
    pub title: String,
    pub kind: Kind,
    pub status: Status,
    /// The items that must be done before this one. Not yet checked to exist.
    pub depends_on: Vec<Slug>,
}

/// The owner's priorities, from `queue.toml`: what happens next, and what waits for the owner.
pub struct Queue {
    /// Items to work on next, most urgent first; none is done or dropped.
    pub next: Vec<Slug>,
    /// Items that wait for the owner (a decision, a review), most urgent first; none is done or
    /// dropped.
    pub owner: Vec<Slug>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QueueFile {
    next: Vec<String>,
    #[serde(default)]
    owner: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryFront {
    title: String,
    date: toml::value::Datetime,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    items: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemFront {
    title: String,
    kind: Kind,
    status: Status,
    #[serde(default)]
    depends_on: Vec<String>,
}

pub fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| Error::Io(path.to_owned(), e))
}

/// The front matter of the note at `path`.
fn front_matter<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let text = read(path)?;
    let front = text
        .strip_prefix("+++\n")
        .and_then(|rest| rest.split_once("\n+++\n"))
        .map(|(front, _body)| front)
        .ok_or_else(|| Error::NoFrontMatter(path.to_owned()))?;
    toml::from_str(front).map_err(|e| Error::Toml(path.to_owned(), Box::new(e)))
}

fn slug(path: &Path, s: &str) -> Result<Slug, Error> {
    Slug::parse(s).ok_or_else(|| Error::BadSlug(path.to_owned(), s.to_owned()))
}

fn slugs(path: &Path, ss: &[String]) -> Result<Vec<Slug>, Error> {
    ss.iter().map(|s| slug(path, s)).collect()
}

fn date(path: &Path, datetime: toml::value::Datetime) -> Result<Date, Error> {
    match datetime {
        toml::value::Datetime {
            date: Some(d),
            time: None,
            offset: None,
        } => Ok(Date {
            year: d.year,
            month: d.month,
            day: d.day,
        }),
        toml::value::Datetime { .. } => Err(Error::NotADate(path.to_owned())),
    }
}

/// The Markdown files in `dir`, as their paths and their names without `.md`.
fn markdown_files(dir: &Path) -> Result<Vec<(PathBuf, String)>, Error> {
    let io_error = |e| Error::Io(dir.to_owned(), e);
    fs::read_dir(dir)
        .map_err(io_error)?
        .filter_map(|dirent| {
            dirent
                .map(|d| {
                    let path = d.path();
                    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
                    let is_markdown = path.extension().is_some_and(|ext| ext == "md");
                    stem.filter(|_| is_markdown).map(|stem| (path, stem))
                })
                .map_err(io_error)
                .transpose()
        })
        .collect()
}

pub fn read_items(dir: &Path) -> Result<Vec<Item>, Error> {
    markdown_files(dir)?
        .into_iter()
        .map(|(path, stem)| {
            let front: ItemFront = front_matter(&path)?;
            Ok(Item {
                id: slug(&path, &stem)?,
                title: front.title,
                kind: front.kind,
                status: front.status,
                depends_on: slugs(&path, &front.depends_on)?,
            })
        })
        .collect()
}

/// The queue at `path`. Each list names open or active items of `plan`, each at most once.
pub fn read_queue(path: &Path, plan: &Plan) -> Result<Queue, Error> {
    let file: QueueFile =
        toml::from_str(&read(path)?).map_err(|e| Error::Toml(path.to_owned(), Box::new(e)))?;
    let queue = |ids: &[String]| -> Result<Vec<Slug>, Error> {
        let ids = slugs(path, ids)?;
        ids.iter().enumerate().try_for_each(|(i, id)| {
            let item = plan
                .item(id)
                .ok_or_else(|| Error::UnknownItem(path.to_owned(), id.clone()))?;
            if ids.iter().take(i).any(|earlier| earlier == id) {
                return Err(Error::DuplicateInQueue(path.to_owned(), id.clone()));
            }
            match item.status {
                Status::Open | Status::Active => Ok(()),
                Status::Done | Status::Dropped => {
                    Err(Error::ClosedItemQueued(path.to_owned(), id.clone()))
                }
            }
        })?;
        Ok(ids)
    };
    Ok(Queue {
        next: queue(&file.next)?,
        owner: queue(&file.owner)?,
    })
}

/// The entries in `dir`, whose `items` must all be items of `plan`.
pub fn read_entries(dir: &Path, plan: &Plan) -> Result<Vec<Entry>, Error> {
    markdown_files(dir)?
        .into_iter()
        .map(|(path, stem)| {
            let front: EntryFront = front_matter(&path)?;
            let items = slugs(&path, &front.items)?;
            if let Some(unknown) = items.iter().find(|id| plan.item(id).is_none()) {
                return Err(Error::UnknownItem(path, unknown.clone()));
            }
            Ok(Entry {
                file: format!("{stem}.md"),
                title: front.title,
                date: date(&path, front.date)?,
                tags: slugs(&path, &front.tags)?,
                items,
            })
        })
        .collect()
}
