//! Generates `index.md` for the devlog from the notes in its `entries/` directory.
//!
//! Each entry is a Markdown file that starts with TOML front matter:
//!
//! ```text
//! +++
//! title = "Project setup"
//! date = 2026-12-23
//! tags = ["setup", "nix"]
//! +++
//! ```
//!
//! Usage: `devlog-index [--check] DEVLOG_DIR`. Without `--check` the index is written; with it,
//! the command fails if the index on disk differs from the generated one.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::{self, Display, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fs, io};

/// The front matter of an entry, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrontMatter {
    title: String,
    date: toml::value::Datetime,
    #[serde(default)]
    tags: Vec<String>,
}

/// A calendar date. Field order makes the derived ordering chronological.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A tag: lowercase ASCII letters, digits and hyphens, so that it is its own Markdown anchor.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Tag(String);

impl Tag {
    fn parse(s: String) -> Option<Self> {
        let valid = !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        valid.then_some(Self(s))
    }
}

/// A devlog entry, parsed and validated.
struct Entry {
    /// The file name, relative to `entries/`.
    file: String,
    title: String,
    date: Date,
    tags: Vec<Tag>,
}

/// Everything that can go wrong.
enum Error {
    Usage,
    Io(PathBuf, io::Error),
    NoFrontMatter(PathBuf),
    Toml(PathBuf, Box<toml::de::Error>),
    NotADate(PathBuf),
    BadTag(PathBuf, String),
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
            Self::BadTag(path, tag) => write!(
                f,
                "{}: tag `{tag}` must be lowercase letters, digits and hyphens",
                path.display()
            ),
            Self::Stale(path) => write!(
                f,
                "{} is out of date: run `nix run .#devlog-index`",
                path.display()
            ),
        }
    }
}

/// What to do with the generated index.
enum Mode {
    Write,
    Check,
}

fn parse_args(args: &[String]) -> Result<(Mode, PathBuf), Error> {
    match args {
        [dir] => Ok((Mode::Write, dir.into())),
        [flag, dir] if flag == "--check" => Ok((Mode::Check, dir.into())),
        _ => Err(Error::Usage),
    }
}

fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| Error::Io(path.to_owned(), e))
}

fn parse_entry(path: &Path, file: String) -> Result<Entry, Error> {
    let text = read(path)?;
    let front = text
        .strip_prefix("+++\n")
        .and_then(|rest| rest.split_once("\n+++\n"))
        .map(|(front, _body)| front)
        .ok_or_else(|| Error::NoFrontMatter(path.to_owned()))?;
    let FrontMatter { title, date, tags } =
        toml::from_str(front).map_err(|e| Error::Toml(path.to_owned(), Box::new(e)))?;
    let date = match date {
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
    }?;
    let tags = tags
        .into_iter()
        .map(|t| Tag::parse(t.clone()).ok_or_else(|| Error::BadTag(path.to_owned(), t)))
        .collect::<Result<_, _>>()?;
    Ok(Entry {
        file,
        title,
        date,
        tags,
    })
}

fn read_entries(dir: &Path) -> Result<Vec<Entry>, Error> {
    let io_error = |e| Error::Io(dir.to_owned(), e);
    fs::read_dir(dir)
        .map_err(io_error)?
        .map(|dirent| dirent.map_err(io_error))
        .filter_map(|dirent| {
            dirent
                .map(|d| {
                    let path = d.path();
                    let is_markdown = path.extension().is_some_and(|ext| ext == "md");
                    is_markdown.then(|| (path, d.file_name().to_string_lossy().into_owned()))
                })
                .transpose()
        })
        .map(|found| found.and_then(|(path, file)| parse_entry(&path, file)))
        .collect()
}

fn link(entry: &Entry) -> String {
    format!("[{}](entries/{})", entry.title, entry.file)
}

/// Renders the index: entries newest first, then the entries under each tag.
fn render(mut entries: Vec<Entry>) -> Result<String, fmt::Error> {
    entries.sort_by(|a, b| (b.date, &b.file).cmp(&(a.date, &a.file)));
    let by_tag: BTreeMap<&Tag, Vec<&Entry>> =
        entries.iter().fold(BTreeMap::new(), |mut by_tag, entry| {
            entry
                .tags
                .iter()
                .for_each(|tag| by_tag.entry(tag).or_insert_with(Vec::new).push(entry));
            by_tag
        });

    let mut out = String::new();
    writeln!(out, "# Devlog")?;
    writeln!(out)?;
    writeln!(
        out,
        "<!-- Generated by `nix run .#devlog-index` from entries/. Do not edit by hand. -->"
    )?;
    writeln!(out)?;
    writeln!(out, "Open items are tracked in [open.md](open.md).")?;
    writeln!(out)?;
    writeln!(out, "## Entries")?;
    writeln!(out)?;
    for entry in &entries {
        let tags: Vec<String> = entry
            .tags
            .iter()
            .map(|Tag(t)| format!("[{t}](#{t})"))
            .collect();
        writeln!(out, "- {} {} · {}", entry.date, link(entry), tags.join(" "))?;
    }
    writeln!(out)?;
    writeln!(out, "## Tags")?;
    for (Tag(tag), tagged) in &by_tag {
        writeln!(out)?;
        writeln!(out, "### {tag}")?;
        writeln!(out)?;
        for entry in tagged {
            writeln!(out, "- {} {}", entry.date, link(entry))?;
        }
    }
    Ok(out)
}

fn run(args: &[String]) -> Result<(), Error> {
    let (mode, dir) = parse_args(args)?;
    let index_path = dir.join("index.md");
    let index = render(read_entries(&dir.join("entries"))?)
        .map_err(|e| Error::Io(index_path.clone(), io::Error::other(e)))?;
    match mode {
        Mode::Write => fs::write(&index_path, index).map_err(|e| Error::Io(index_path, e)),
        Mode::Check => {
            let on_disk = read(&index_path)?;
            if on_disk == index {
                Ok(())
            } else {
                Err(Error::Stale(index_path))
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("devlog-index: {e}");
            ExitCode::FAILURE
        }
    }
}
