use std::process::Command;

use anyhow::Result;

use crate::repository::output;
use crate::{Kind, Operation, Repository};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    /// The name with that of its remote, if it is only there.
    pub reference: String,
    pub age: String,
    pub is_current: bool,
}

impl Branch {
    pub fn is_local(&self) -> bool {
        self.name == self.reference
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merged {
    Done,
    Conflicts,
}

impl Repository {
    /// The branches by their last commit, and then those that only a remote has.
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let mut branches: Vec<Branch> = Vec::new();
        for (refs, depth) in [("refs/heads", 2), ("refs/remotes", 3)] {
            let format = format!(
                "--format=%(refname:lstrip={depth})%00%(refname:lstrip=2)%00%(committerdate:relative)%00%(HEAD)"
            );
            let mut command = self.reading();
            command.args(["for-each-ref", "--sort=-committerdate", &format, refs]);
            for line in output(&mut command)?.lines() {
                let fields: Vec<_> = line.split('\0').collect();
                if let [name, reference, age, head] = fields[..]
                    && name != "HEAD"
                    && !branches.iter().any(|known| known.name == name)
                {
                    branches.push(Branch {
                        name: name.into(),
                        reference: reference.into(),
                        age: age.into(),
                        is_current: head == "*",
                    });
                }
            }
        }
        Ok(branches)
    }

    pub fn switch(&self, branch: &str) -> Result<()> {
        output(self.working().args(["switch", "--quiet", branch])).map(drop)
    }

    /// By its short name, Git refuses a branch that more than one remote has.
    pub fn track(&self, reference: &str) -> Result<()> {
        let track = ["switch", "--quiet", "--track", reference];
        output(self.working().args(track)).map(drop)
    }

    pub fn create_branch(&self, name: &str) -> Result<()> {
        output(self.working().args(["switch", "--quiet", "--create", name])).map(drop)
    }

    /// Git refuses this for a branch with commits that no other one has.
    pub fn delete_branch(&self, name: &str) -> Result<()> {
        output(self.working().args(["branch", "--delete", name])).map(drop)
    }

    pub fn merge(&self, reference: &str) -> Result<Merged> {
        self.merged(self.working().args(["merge", "--no-edit", reference]))
    }

    pub fn rebase(&self, reference: &str) -> Result<Merged> {
        self.merged(self.working().args(["rebase", "--autostash", reference]))
    }

    /// Goes on once the conflicts are resolved in the files.
    pub fn resume(&self, operation: Operation) -> Result<Merged> {
        let changes = self.status()?.changes.into_iter();
        let resolved = changes.filter(|it| it.kind == Kind::Conflicted);
        self.add(&resolved.collect::<Vec<_>>())?;
        self.merged(self.working().args([command(operation), "--continue"]))
    }

    pub fn abort(&self, operation: Operation) -> Result<()> {
        output(self.working().args([command(operation), "--abort"])).map(drop)
    }

    fn merged(&self, command: &mut Command) -> Result<Merged> {
        match output(command) {
            Ok(_) => Ok(Merged::Done),
            Err(_) if self.has_conflicts()? => Ok(Merged::Conflicts),
            Err(error) => Err(error),
        }
    }

    fn has_conflicts(&self) -> Result<bool> {
        let changes = self.status()?.changes;
        Ok(changes.iter().any(|it| it.kind == Kind::Conflicted))
    }
}

fn command(operation: Operation) -> &'static str {
    match operation {
        Operation::Merge => "merge",
        Operation::Rebase => "rebase",
    }
}
