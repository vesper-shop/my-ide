use std::ops::Range;
use std::path::{Path, PathBuf};

use project::{FileMatches, lines, scan};

use crate::Source;

/// Whether the answer is still wanted.
pub type Running<'a> = &'a (dyn Fn() -> bool + Sync);

pub struct Reference {
    pub root: PathBuf,
    pub file: PathBuf,
    /// What the editor shows, which may not be saved yet.
    pub text: String,
    pub offset: usize,
}

pub struct Found {
    pub name: String,
    pub places: Places,
}

pub enum Places {
    Declarations(Vec<FileMatches>),
    Uses(Vec<FileMatches>),
}

impl Reference {
    /// Where the name is declared, or its uses when this is the declaration.
    pub fn declarations(&self, running: Running) -> Option<Found> {
        let source = Source::parse(&self.file, &self.text)?;
        let range = source.name_at(self.offset)?;
        let variable = source.variable(&range);
        if variable.as_ref() == Some(&range) || source.declarations().contains(&range) {
            return self.uses(running);
        }
        let name = self.text[range].to_string();
        let mut found = match variable {
            Some(name) => self.local_lookup(vec![name]),
            None => self.folder_lookup(&name, running, |source| {
                let declared = source.declarations().iter().cloned();
                declared
                    .filter(|range| source.text(range) == name)
                    .collect()
            }),
        };
        found.sort_by_key(|file| Path::new(&file.path) != self.file);
        let places = Places::Declarations(found);
        Some(Found { name, places })
    }

    pub fn uses(&self, running: Running) -> Option<Found> {
        let source = Source::parse(&self.file, &self.text)?;
        let range = source.name_at(self.offset)?;
        let name = self.text[range.clone()].to_string();
        let found = match source.variable(&range) {
            Some(_) => self.local_lookup(source.name_uses(&range)),
            None => self.folder_lookup(&name, running, |source| source.uses(&name)),
        };
        let places = Places::Uses(found);
        Some(Found { name, places })
    }

    fn local_lookup(&self, ranges: Vec<Range<usize>>) -> Vec<FileMatches> {
        vec![FileMatches {
            path: self.file.to_string_lossy().into_owned(),
            lines: lines(&self.text, ranges),
        }]
    }

    fn folder_lookup(
        &self,
        name: &str,
        running: Running,
        find: impl Fn(&Source) -> Vec<Range<usize>> + Sync,
    ) -> Vec<FileMatches> {
        scan(&self.root, running, |file, text| {
            let text = if file == self.file { &self.text } else { text };
            // Parsing takes much longer than this check.
            let source = text.contains(name).then(|| Source::parse(file, text));
            let ranges = source.flatten().map(|source| find(&source));
            lines(text, ranges.into_iter().flatten())
        })
    }
}
