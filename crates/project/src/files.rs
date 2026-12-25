use std::cmp::Reverse;
use std::path::Path;
use std::sync::mpsc;

use ignore::WalkState;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher};

use crate::walk;

/// With `/` on Windows too, as in Git.
pub fn relative(root: &Path, path: &Path) -> Option<String> {
    let path = path.strip_prefix(root).ok()?.to_string_lossy();
    Some(if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into_owned()
    })
}

pub fn files(root: &Path) -> Vec<String> {
    let (sender, files) = mpsc::channel();
    walk(root).build_parallel().run(|| {
        let sender = sender.clone();
        Box::new(move |entry| {
            // One unreadable folder must not hide the rest of the project.
            if let Ok(entry) = entry
                && let Some(kind) = entry.file_type()
                && (kind.is_file() || kind.is_symlink() && entry.path().is_file())
                && let Some(path) = relative(root, entry.path())
                && sender.send(path).is_err()
            {
                return WalkState::Quit;
            }
            WalkState::Continue
        })
    });
    drop(sender);
    let mut files: Vec<_> = files.into_iter().collect();
    files.sort_unstable();
    files
}

pub fn matching(files: &[String], query: &str, limit: usize) -> Vec<String> {
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let mut matches = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart)
        .match_list(files, &mut matcher);
    if !query.is_empty() {
        matches.sort_by_key(|(file, score)| (Reverse(*score), file.len()));
    }
    let best = matches.into_iter().take(limit);
    best.map(|(file, _)| file.clone()).collect()
}
