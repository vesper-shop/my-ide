mod common;

use common::{Project, run};
use git::{Kind, Merged, Operation, Pulled};
use tempfile::TempDir;

impl Project {
    /// A branch `side` and the current `main`, which changed the same line.
    fn conflict() -> Self {
        let project = Self::new();
        project.write("a.txt", "one\n");
        project.commit_all("First");
        project.repository.create_branch("side").unwrap();
        project.write("a.txt", "side\n");
        project.commit_all("Side");
        project.repository.switch("main").unwrap();
        project.write("a.txt", "main\n");
        project.commit_all("Main");
        project
    }

    fn subjects(&self) -> Vec<String> {
        let log = self.repository.log(10, None).unwrap().into_iter();
        log.map(|commit| commit.subject).collect()
    }
}

fn remote() -> TempDir {
    let remote = tempfile::tempdir().unwrap();
    let options = ["init", "--quiet", "--bare", "--initial-branch=main"];
    run(remote.path(), &options);
    remote
}

fn clone(remote: &TempDir) -> Project {
    let dir = tempfile::tempdir().unwrap();
    let url = remote.path().to_str().unwrap();
    let config = "core.autocrlf=false";
    run(
        dir.path(),
        &["clone", "--quiet", "--config", config, url, "."],
    );
    Project::configured(dir)
}

#[test]
fn local_branches() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.commit_all("First");
    project.repository.create_branch("other").unwrap();
    assert_eq!(project.repository.status().unwrap().branch, "other");
    project.write("a.txt", "two\n");
    project.commit_all("Second");
    project.repository.switch("main").unwrap();
    assert_eq!(project.repository.status().unwrap().branch, "main");
    let error = project.repository.switch("missing").unwrap_err();
    assert!(error.to_string().contains("missing"), "{error}");

    assert!(project.repository.delete_branch("other").is_err());
    let merged = project.repository.merge("other").unwrap();
    assert_eq!(merged, Merged::Done);
    project.repository.delete_branch("other").unwrap();
    let branches = project.repository.branches().unwrap();
    assert!(branches.len() == 1 && branches[0].is_current && branches[0].is_local());
}

#[test]
fn merge_conflict() {
    let project = Project::conflict();
    let repository = &project.repository;
    assert_eq!(repository.merge("side").unwrap(), Merged::Conflicts);
    assert_eq!(project.changes(), [("a.txt".into(), Kind::Conflicted)]);
    let operation = repository.status().unwrap().operation;
    assert_eq!(operation, Some(Operation::Merge));
    assert!(repository.patch().unwrap().contains("+<<<<<<< HEAD"));

    let error = repository.resume(Operation::Merge).unwrap_err();
    assert_eq!(error.to_string(), "a.txt still has conflicts.");
    project.write("a.txt", "both\n");
    assert_eq!(repository.resume(Operation::Merge).unwrap(), Merged::Done);
    assert_eq!(project.changes(), []);
    assert_eq!(repository.status().unwrap().operation, None);
    assert_eq!(project.subjects()[0], "Merge branch 'side'");
}

#[test]
fn rebase_conflict() {
    let project = Project::conflict();
    let repository = &project.repository;
    assert_eq!(repository.rebase("side").unwrap(), Merged::Conflicts);
    repository.abort(Operation::Rebase).unwrap();
    assert_eq!(project.subjects(), ["Main", "First"]);
    assert_eq!(project.read("a.txt"), "main\n");

    assert_eq!(repository.rebase("side").unwrap(), Merged::Conflicts);
    project.write("a.txt", "both\n");
    assert_eq!(repository.resume(Operation::Rebase).unwrap(), Merged::Done);
    assert_eq!(project.subjects(), ["Main", "Side", "First"]);
}

#[test]
fn pull_and_push() {
    let remote = remote();
    let here = clone(&remote);
    here.write("a.txt", "one\n");
    here.commit_all("First");
    here.repository.push().unwrap();
    let there = clone(&remote);
    assert_eq!(there.repository.pull().unwrap(), Pulled::Commits(0));

    here.write("a.txt", "two\n");
    here.commit_all("Second");
    assert_eq!(here.repository.status().unwrap().ahead, 1);
    here.repository.push().unwrap();
    assert_eq!(here.repository.status().unwrap().ahead, 0);
    assert_eq!(there.repository.pull().unwrap(), Pulled::Commits(1));
    assert_eq!(there.read("a.txt"), "two\n");
    assert!(here.repository.undo_commit().is_err());

    here.write("a.txt", "three\n");
    here.commit_all("Third");
    here.repository.push().unwrap();
    there.repository.fetch().unwrap();
    assert_eq!(there.repository.status().unwrap().behind, 1);
    there.write("b.txt", "one\n");
    there.commit_all("Other");
    assert!(there.repository.push().is_err());
    assert_eq!(there.repository.pull().unwrap(), Pulled::Diverged);
    let rebased = there.repository.rebase("@{upstream}").unwrap();
    assert_eq!(rebased, Merged::Done);
    there.repository.push().unwrap();
    assert_eq!(there.subjects(), ["Other", "Third", "Second", "First"]);
}

#[test]
fn remote_branches() {
    let remote = remote();
    let here = clone(&remote);
    here.write("a.txt", "one\n");
    here.commit_all("First");
    here.repository.push().unwrap();
    here.repository.create_branch("new").unwrap();
    let status = here.repository.status().unwrap();
    assert!(status.has_remote && status.upstream.is_none());
    here.repository.push().unwrap();
    let upstream = here.repository.status().unwrap().upstream;
    assert_eq!(upstream.as_deref(), Some("origin/new"));

    let there = clone(&remote);
    let branches = there.repository.branches().unwrap();
    let new = branches.iter().find(|branch| branch.name == "new").unwrap();
    assert!(new.reference == "origin/new" && !new.is_local());
    there.repository.track(&new.reference).unwrap();
    assert_eq!(there.repository.status().unwrap().branch, "new");
}

#[test]
fn missing_upstream() {
    let remote = remote();
    let here = clone(&remote);
    here.write("a.txt", "one\n");
    here.commit_all("First");
    here.write("a.txt", "two\n");
    here.commit_all("Second");
    // The branch to pull from is only a name until the first push.
    assert_eq!(here.repository.status().unwrap().upstream, None);
    assert_eq!(here.repository.undo_commit().unwrap(), "Second");
}

#[test]
fn two_remotes() {
    let (origin, fork) = (remote(), remote());
    let here = clone(&origin);
    here.write("a.txt", "one\n");
    here.commit_all("First");
    let url = fork.path().to_str().unwrap();
    run(here.dir.path(), &["remote", "add", "fork", url]);
    for name in ["origin", "fork"] {
        run(here.dir.path(), &["push", "--quiet", name, "main:new"]);
    }
    let branches = here.repository.branches().unwrap();
    let new = branches.iter().find(|branch| branch.name == "new").unwrap();
    here.repository.track(&new.reference).unwrap();
    let status = here.repository.status().unwrap();
    assert_eq!(status.branch, "new");
    assert_eq!(status.upstream.as_ref(), Some(&new.reference));
}
