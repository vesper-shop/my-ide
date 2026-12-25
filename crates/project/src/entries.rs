use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use crate::walk;

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_ignored: bool,
}

pub fn entries(folder: &Path) -> io::Result<Vec<Entry>> {
    let kept = walk(folder).max_depth(Some(1)).build();
    let kept: HashSet<_> = kept.flatten().map(|entry| entry.into_path()).collect();
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" || name == ".DS_Store" {
            continue;
        }
        let path = entry.path();
        // Follows links, so that a linked folder can be expanded.
        let is_dir = path.is_dir();
        let is_ignored = !kept.contains(&path);
        entries.push(Entry {
            path,
            name,
            is_dir,
            is_ignored,
        });
    }
    entries.sort_by_cached_key(|entry| (!entry.is_dir, entry.name.to_lowercase()));
    Ok(entries)
}
