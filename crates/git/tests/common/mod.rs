#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use git::{Kind, Repository};
use tempfile::TempDir;

pub struct Project {
    pub dir: TempDir,
    pub repository: Repository,
}

pub fn run(folder: &Path, arguments: &[&str]) {
    let mut command = Command::new("git");
    let output = command
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{arguments:?}: {output:?}");
}

impl Project {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &["init", "--quiet", "--initial-branch=main"]);
        Self::configured(dir)
    }

    pub fn configured(dir: TempDir) -> Self {
        for (key, value) in [
            ("user.name", "Someone"),
            ("user.email", "someone@example.com"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            run(dir.path(), &["config", key, value]);
        }
        let repository = Repository::containing(dir.path()).unwrap();
        Self { dir, repository }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }

    pub fn changes(&self) -> Vec<(String, Kind)> {
        let changes = self.repository.status().unwrap().changes.into_iter();
        changes.map(|change| (change.path, change.kind)).collect()
    }

    pub fn commit_all(&self, message: &str) {
        let changes = self.repository.status().unwrap().changes;
        self.repository.commit(message, &changes).unwrap();
    }
}
