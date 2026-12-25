mod entries;
mod files;
mod search;

use std::path::Path;

use ignore::WalkBuilder;

pub use entries::{Entry, entries};
pub use files::{files, matching, relative};
pub use search::{FileMatches, LINE_LIMIT, Line, lines, scan, search};

fn walk(root: &Path) -> WalkBuilder {
    let mut walk = WalkBuilder::new(root);
    walk.hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git");
    walk
}
