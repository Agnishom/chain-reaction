//! Generates the devlog's `index.md` and `plan.md` from its notes, and checks them.
//!
//! The devlog has two kinds of notes, each a Markdown file starting with TOML front matter
//! between `+++` lines:
//!
//! - **Entries** (`entries/*.md`) record what happened, when:
//!
//!   ```text
//!   +++
//!   title = "Project setup"
//!   date = 2026-12-23
//!   tags = ["setup", "nix"]
//!   items = ["mathlib"]        # optional: the plan items this entry is about
//!   +++
//!   ```
//!
//! - **Items** (`items/<id>.md`) are the units of planned work: features, slices, tasks,
//!   questions and theorems. They form a directed acyclic graph through `depends_on`:
//!
//!   ```text
//!   +++
//!   title = "Package Mathlib for the Nix build"
//!   kind = "task"              # feature | slice | task | question | theorem
//!   status = "open"            # open | active | done | dropped
//!   depends_on = []            # ids of items that must be done first
//!   +++
//!   ```
//!
//! The owner's priorities are in `queue.toml`, as two ordered lists of open or active items:
//!
//! ```text
//! next = ["engine-rules", "board-ui"]   # what happens next, most urgent first
//! owner = ["literature-survey"]         # optional: what waits for the owner
//! ```
//!
//! Usage: `devlog-index [--check] DEVLOG_DIR`. Without `--check` the generated files are
//! written; with it, the command fails if any differs from what is on disk.

mod error;
mod note;
mod plan;
mod render;
mod slug;

use error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// What to do with the generated files.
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

fn emit(mode: &Mode, path: &Path, contents: &str) -> Result<(), Error> {
    match mode {
        Mode::Write => fs::write(path, contents).map_err(|e| Error::Io(path.to_owned(), e)),
        Mode::Check => {
            let on_disk = note::read(path)?;
            if on_disk == contents {
                Ok(())
            } else {
                Err(Error::Stale(path.to_owned()))
            }
        }
    }
}

fn run(args: &[String]) -> Result<(), Error> {
    let (mode, dir) = parse_args(args)?;
    let items = note::read_items(&dir.join("items"))?;
    let plan = plan::Plan::new(items)?;
    let entries = note::read_entries(&dir.join("entries"), &plan)?;
    let queue = note::read_queue(&dir.join("queue.toml"), &plan)?;
    emit(&mode, &dir.join("index.md"), &render::index(&entries))?;
    emit(
        &mode,
        &dir.join("plan.md"),
        &render::plan(&plan, &entries, &queue),
    )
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
