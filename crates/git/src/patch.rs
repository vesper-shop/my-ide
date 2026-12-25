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
        let mut command = self.reading();
        command.current_dir(file.parent()?);
        let file = file.file_name()?.to_str()?;
        command.args(["cat-file", "--filters", &format!("HEAD:./{file}")]);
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
        let mut new = self.reading();
        let new = output(new.args(["ls-files", "-z", "--others", "--exclude-standard"]))?;
        // Git cannot compare a repository inside this one, which it lists as a folder.
        let inner = new.split('\0').filter(|path| path.ends_with('/'));
        let mut add = self.reading();
        add.env("GIT_INDEX_FILE", &copy);
        add.args(["add", "--intent-to-add", "--", "."]);
        output(add.args(inner.map(|path| format!(":(exclude,literal){path}"))))?;

        let base = if self.has_commits() {
            "HEAD".into()
        } else {
            // Everything is new compared with an empty folder.
            let mut empty = self.reading();
            output(empty.args(["hash-object", "-t", "tree", "--stdin"]))?
        };
        let mut diff = self.reading();
        diff.env("GIT_INDEX_FILE", &copy);
        // Without the dashes, a folder named `head` is taken for the commit.
        output(diff.arg("diff").args(PATCH).args([base.trim_end(), "--"]))
    }

    pub fn commit_patch(&self, id: &str) -> Result<String> {
        let mut show = self.reading();
        show.args(["show", "--format=", "--diff-merges=first-parent"]);
        output(show.args(PATCH).arg(id))
    }
}
