use std::path::Path;

use anyhow::Result;

use crate::Repository;
use crate::repository::output;

const PATCH: [&str; 6] = [
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

impl Repository {
    pub fn committed(&self, file: &Path) -> Option<String> {
        let file = file.strip_prefix(self.root()).ok()?.to_str()?;
        let mut command = self.reading();
        command.args(["cat-file", "--filters", &format!("HEAD:{file}")]);
        // Git reports a file that is not in the last commit as an error.
        output(&mut command).ok()
    }

    pub fn patch(&self) -> Result<String> {
        // Git compares only the files in its index, so this adds the new ones to a copy.
        let folder = tempfile::tempdir()?;
        let copy = folder.path().join("index");
        let index = output(self.reading().args(["rev-parse", "--git-path", "index"]))?;
        let index = self.root().join(index.trim_end());
        if index.exists() {
            std::fs::copy(index, &copy)?;
        }
        let mut add = self.reading();
        add.env("GIT_INDEX_FILE", &copy);
        output(add.args(["add", "--intent-to-add", "."]))?;

        let mut head = self.reading();
        let head = output(head.args(["rev-parse", "--verify", "--quiet", "HEAD"]));
        let base = match head {
            Ok(head) => head,
            // Before the first commit, everything is new compared with an empty folder.
            Err(_) => output(
                self.reading()
                    .args(["hash-object", "-t", "tree", "--stdin"]),
            )?,
        };
        let mut diff = self.reading();
        diff.env("GIT_INDEX_FILE", &copy);
        output(diff.arg("diff").args(PATCH).arg(base.trim_end()))
    }

    pub fn commit_patch(&self, id: &str) -> Result<String> {
        let mut show = self.reading();
        show.args(["show", "--format=", "--diff-merges=first-parent"]);
        output(show.args(PATCH).arg(id))
    }
}
