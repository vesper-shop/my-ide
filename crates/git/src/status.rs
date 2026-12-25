use anyhow::{Context, Result};

use crate::Repository;
use crate::repository::output;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Modified,
    Deleted,
    Conflicted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub kind: Kind,
    pub(crate) is_tracked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Merge,
    Rebase,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: String,
    pub upstream: Option<String>,
    pub has_remote: bool,
    pub operation: Option<Operation>,
    pub ahead: usize,
    pub behind: usize,
    pub changes: Vec<Change>,
}

impl Repository {
    pub fn status(&self) -> Result<Status> {
        let options = ["--porcelain=v2", "--branch", "-z", "--no-renames"];
        let mut command = self.reading();
        command.arg("status").args(options);
        let status = Status::parse(&output(command.arg("--untracked-files=all"))?)?;
        Ok(Status {
            has_remote: !output(self.reading().arg("remote"))?.is_empty(),
            operation: self.operation()?,
            ..status
        })
    }

    pub(crate) fn operation(&self) -> Result<Option<Operation>> {
        let marks = [
            ("MERGE_HEAD", Operation::Merge),
            ("rebase-merge", Operation::Rebase),
            ("rebase-apply", Operation::Rebase),
        ];
        let mut paths = self.reading();
        paths.arg("rev-parse");
        for (name, _) in marks {
            paths.args(["--git-path", name]);
        }
        let paths = output(&mut paths)?;
        let mut found = paths.lines().zip(marks);
        let found = found.find(|(path, _)| self.root().join(path).exists());
        Ok(found.map(|(_, (_, operation))| operation))
    }
}

impl Status {
    /// Reads `git status --porcelain=v2 --branch -z`.
    fn parse(text: &str) -> Result<Self> {
        let mut status = Self::default();
        for record in text.split_terminator('\0') {
            let Some((mark, rest)) = record.split_once(' ') else {
                continue;
            };
            match mark {
                "#" => status.parse_header(rest)?,
                "?" => status.changes.push(Change {
                    // Only a repository inside this one is listed as a folder.
                    path: rest.trim_end_matches('/').into(),
                    kind: Kind::Added,
                    is_tracked: false,
                }),
                "1" => status.changes.push(tracked(rest, 7)?),
                "u" => status.changes.push(Change {
                    kind: Kind::Conflicted,
                    ..tracked(rest, 9)?
                }),
                _ => {}
            }
        }
        // Git counts no commits while the remote branch is missing.
        let mut records = text.split_terminator('\0');
        if !records.any(|record| record.starts_with("# branch.ab ")) {
            status.upstream = None;
        }
        status.changes.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(status)
    }

    fn parse_header(&mut self, header: &str) -> Result<()> {
        match header.split_once(' ') {
            Some(("branch.head", branch)) => self.branch = branch.into(),
            Some(("branch.upstream", upstream)) => self.upstream = Some(upstream.into()),
            Some(("branch.ab", counts)) => {
                let counts = counts.split_once(' ').context("No commit counts")?;
                self.ahead = counts.0.trim_start_matches('+').parse()?;
                self.behind = counts.1.trim_start_matches('-').parse()?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn tracked(record: &str, fields_before_path: usize) -> Result<Change> {
    let path = record
        .splitn(fields_before_path + 1, ' ')
        .nth(fields_before_path);
    let path = path.context("No path in the status")?;
    let kind = match record.as_bytes() {
        [_, b'D', ..] | [b'D', b'.', ..] => Kind::Deleted,
        [b'A', ..] => Kind::Added,
        _ => Kind::Modified,
    };
    Ok(Change {
        path: path.into(),
        kind,
        is_tracked: true,
    })
}
