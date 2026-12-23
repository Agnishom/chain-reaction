//! Slugs: the names of tags and items.

use std::fmt::{self, Display};

/// A non-empty string of lowercase ASCII letters, digits and hyphens. A slug is its own Markdown
/// heading anchor, so headings named by slugs can be linked to as `#slug`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slug(String);

impl Slug {
    /// The slug spelled `s`, if `s` is one.
    pub fn parse(s: &str) -> Option<Self> {
        let valid = !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        valid.then(|| Self(s.to_owned()))
    }
}

impl Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
