use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::repository::output;
use crate::{Change, Kind, Repository};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub subject: String,
    pub body: String,
    /// The branches and tags at this commit.
    pub refs: String,
    pub author: String,
    /// How long ago it was made, in words.
    pub age: String,
}

impl Repository {
    /// The newest commits on this branch, or only those that changed `file`.
    pub fn log(&self, limit: usize, file: Option<&Path>) -> Result<Vec<Commit>> {
        let mut log = self.reading();
        log.args(["log", "-z", "--format=%H%x00%s%x00%b%x00%D%x00%an%x00%ar"]);
        log.arg(format!("--max-count={limit}"));
        if let Some(file) = file {
            log.args(["--follow", "--"]).arg(file);
        }
        let log = output(&mut log)?;
        let fields: Vec<_> = log.split_terminator('\0').map(String::from).collect();
        let (commits, _) = fields.as_chunks();
        let commits = commits.iter().cloned();
        let commits = commits.map(|[id, subject, body, refs, author, age]| Commit {
            id,
            subject,
            body: body.trim().into(),
            refs,
            author,
            age,
        });
        Ok(commits.collect())
    }

    pub fn commit(&self, message: &str, changes: &[Change]) -> Result<()> {
        // Git commits by path only what is in its index and has no conflicts there.
        let new = changes.iter().cloned();
        let new = new.filter(|change| !change.is_tracked || change.kind == Kind::Conflicted);
        self.add(&new.collect::<Vec<_>>())?;
        let commit = ["commit", "--quiet", "--message", message, "--only"];
        self.path_command(&commit, changes)
    }

    pub(crate) fn add(&self, changes: &[Change]) -> Result<()> {
        for change in changes {
            let file = self.root().join(&change.path);
            if change.kind == Kind::Conflicted
                && file.exists()
                && String::from_utf8_lossy(&std::fs::read(file)?)
                    .lines()
                    .any(|line| line.starts_with("<<<<<<< "))
            {
                bail!("{} still has conflicts.", change.path);
            }
        }
        self.path_command(&["add", "--all"], changes)
    }

    fn path_command(&self, arguments: &[&str], changes: &[Change]) -> Result<()> {
        // Without a path, these commands are about every file.
        if changes.is_empty() {
            return Ok(());
        }
        let mut command = self.working();
        command.args(arguments).arg("--");
        // A name such as `[id].ts` is not a pattern.
        let paths = changes.iter().map(|it| format!(":(literal){}", it.path));
        output(command.args(paths)).map(drop)
    }

    /// Takes the last commit back, keeps its changes and returns its message.
    pub fn undo_commit(&self) -> Result<String> {
        let status = self.status()?;
        if status.upstream.is_some() && status.ahead == 0 {
            bail!("The last commit is already pushed.");
        }
        let mut parent = self.reading();
        output(parent.args(["rev-parse", "--verify", "--quiet", "HEAD~1"]))
            .context("There is no commit before the last one.")?;
        let message = output(self.reading().args(["log", "--max-count=1", "--format=%B"]))?;
        output(
            self.working()
                .args(["reset", "--quiet", "--soft", "HEAD~1"]),
        )?;
        Ok(message.trim().into())
    }

    /// Puts the files back as they are in the last commit, and deletes those that are not in it.
    pub fn discard(&self, changes: &[Change]) -> Result<()> {
        let changes = changes.iter().cloned();
        let (tracked, new): (Vec<_>, Vec<_>) = changes.partition(|change| change.is_tracked);
        let restore = ["restore", "--source=HEAD", "--staged", "--worktree"];
        self.path_command(&restore, &tracked)?;
        for change in new {
            std::fs::remove_file(self.root().join(&change.path)).context(change.path)?;
        }
        Ok(())
    }
}
