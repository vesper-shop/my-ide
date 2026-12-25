use anyhow::{Context, Result};

use crate::Repository;
use crate::repository::output;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulled {
    /// How many commits are new here.
    Commits(usize),
    /// Both sides have commits that the other one lacks, so nothing was changed.
    Diverged,
}

impl Repository {
    pub fn fetch(&self) -> Result<()> {
        output(self.working().args(["fetch", "--quiet", "--all"])).map(drop)
    }

    pub fn pull(&self) -> Result<Pulled> {
        output(self.working().args(["fetch", "--quiet"]))?;
        let mut counts = self.reading();
        counts.args(["rev-list", "--left-right", "--count", "@{upstream}...HEAD"]);
        let counts = output(&mut counts)?;
        let (behind, ahead) = counts.trim().split_once('\t').context("No commit counts")?;
        let behind = behind.parse()?;
        if behind > 0 && ahead != "0" {
            return Ok(Pulled::Diverged);
        }
        if behind > 0 {
            output(self.working().args(["merge", "--ff-only", "@{upstream}"]))?;
        }
        Ok(Pulled::Commits(behind))
    }

    pub fn push(&self) -> Result<()> {
        let mut push = self.working();
        // A new branch gets one of the same name on the remote.
        push.args(["-c", "push.autoSetupRemote=true", "push", "--quiet"]);
        output(&mut push).map(drop)
    }
}
