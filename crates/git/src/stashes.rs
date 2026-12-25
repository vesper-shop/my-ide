use anyhow::{Result, bail};

use crate::Repository;
use crate::repository::output;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    pub id: String,
    pub subject: String,
    pub age: String,
}

impl Repository {
    pub fn stash(&self) -> Result<()> {
        // Git reports success without a stash.
        if self.status()?.changes.is_empty() {
            bail!("There are no changes to stash.");
        }
        let mut stash = self.working();
        output(stash.args(["stash", "push", "--quiet", "--include-untracked"])).map(drop)
    }

    pub fn stashes(&self) -> Result<Vec<Stash>> {
        let mut list = self.reading();
        list.args(["stash", "list", "-z", "--format=%gd%x00%gs%x00%ar"]);
        let list = output(&mut list)?;
        let fields: Vec<_> = list.split_terminator('\0').map(String::from).collect();
        let (stashes, _) = fields.as_chunks();
        let stashes = stashes.iter().cloned();
        Ok(stashes
            .map(|[id, subject, age]| Stash { id, subject, age })
            .collect())
    }

    /// The stash stays in the list if it conflicts with the files.
    pub fn restore_stash(&self, id: &str) -> Result<()> {
        output(self.working().args(["stash", "pop", "--quiet", id])).map(drop)
    }
}
