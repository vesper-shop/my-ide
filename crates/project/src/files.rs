use std::cmp::Reverse;
use std::path::Path;
use std::sync::mpsc;

use ignore::WalkState;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher};

use crate::walk;

pub fn files(root: &Path) -> Vec<String> {
    let (sender, files) = mpsc::channel();
    walk(root).build_parallel().run(|| {
        let sender = sender.clone();
        Box::new(move |entry| {
            // One unreadable folder must not hide the rest of the project.
            if let Ok(entry) = entry
                && entry.file_type().is_some_and(|kind| kind.is_file())
                && let Ok(path) = entry.path().strip_prefix(root)
                && sender.send(path.to_string_lossy().into_owned()).is_err()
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
