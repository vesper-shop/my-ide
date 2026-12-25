use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use ignore::WalkState;
use regex::RegexBuilder;

use crate::{relative, walk};

pub const LINE_LIMIT: usize = 500;
// Larger files are data rather than source, and reading them all would stall a search.
const FILE_SIZE: u64 = 8 * 1024 * 1024;
// A minified file is a single line of megabytes.
const LINE_LENGTH: usize = 240;
// The match has to be among the 75 characters or so that a row shows.
const LEAD: usize = 60;

#[derive(Debug, PartialEq)]
pub struct FileMatches {
    pub path: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, PartialEq)]
pub struct Line {
    pub number: usize,
    pub text: String,
    /// The match, in bytes of `text`.
    pub found: Range<usize>,
    /// The match, in bytes of the file.
    pub range: Range<usize>,
}

/// Lines that contain `query`, in any case when it is all lowercase.
pub fn search(
    root: &Path,
    query: &str,
    running: impl Fn() -> bool + Sync,
) -> Result<Vec<FileMatches>, regex::Error> {
    let pattern = RegexBuilder::new(&regex::escape(query))
        .case_insensitive(!query.chars().any(char::is_uppercase))
        .build()?;
    Ok(scan(root, running, |_, text| {
        lines(text, pattern.find_iter(text).map(|found| found.range()))
    }))
}

/// Runs `find` on the path from the root and the text of every file, and keeps the files in which it
/// finds lines.
pub fn scan(
    root: &Path,
    running: impl Fn() -> bool + Sync,
    find: impl Fn(&Path, &str) -> Vec<Line> + Sync,
) -> Vec<FileMatches> {
    let (sender, found) = mpsc::channel();
    let count = AtomicUsize::new(0);
    walk(root)
        .max_filesize(Some(FILE_SIZE))
        .build_parallel()
        .run(|| {
            let sender = sender.clone();
            let (find, running, count) = (&find, &running, &count);
            Box::new(move |entry| {
                if !running() || count.load(Ordering::Relaxed) >= LINE_LIMIT {
                    return WalkState::Quit;
                }
                // Binary files are not UTF-8, so reading them as text skips them.
                if let Ok(entry) = entry
                    && entry.file_type().is_some_and(|kind| kind.is_file())
                    && let Some(path) = relative(root, entry.path())
                    && let Ok(text) = std::fs::read_to_string(entry.path())
                {
                    let lines = find(Path::new(&path), &text);
                    count.fetch_add(lines.len(), Ordering::Relaxed);
                    if !lines.is_empty() && sender.send(FileMatches { path, lines }).is_err() {
                        return WalkState::Quit;
                    }
                }
                WalkState::Continue
            })
        });
    drop(sender);

    let mut found: Vec<_> = found.into_iter().collect();
    found.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let mut left = LINE_LIMIT;
    found.retain_mut(|file| {
        file.lines.truncate(left);
        left -= file.lines.len();
        !file.lines.is_empty()
    });
    found
}

pub fn lines(text: &str, matches: impl IntoIterator<Item = Range<usize>>) -> Vec<Line> {
    let mut lines = Vec::new();
    let (mut number, mut offset) = (1, 0);
    for found in matches {
        // The last line ends the text, and any other one ends before `offset`.
        if found.start < offset || offset > text.len() {
            continue;
        }
        let skipped = &text[offset..found.start];
        number += skipped.matches('\n').count();
        let start = skipped.rfind('\n').map_or(offset, |at| offset + at + 1);
        let length = text[found.end..].find('\n');
        let end = length.map_or(text.len(), |length| found.end + length);
        lines.push(line(number, text, start..end, found));
        if lines.len() == LINE_LIMIT {
            break;
        }
        (number, offset) = (number + 1, end + 1);
    }
    lines
}

fn line(number: usize, text: &str, range: Range<usize>, found: Range<usize>) -> Line {
    let before = &text[range.start..found.start];
    let indented = found.start - before.trim_start().len();
    let near = text.floor_char_boundary(found.start.saturating_sub(LEAD));
    let start = indented.max(near);
    let end = range.end.min(text.floor_char_boundary(start + LINE_LENGTH));
    Line {
        number,
        text: text[start..end].trim_end_matches('\r').to_string(),
        found: found.start - start..found.end.min(end) - start,
        range: found,
    }
}
