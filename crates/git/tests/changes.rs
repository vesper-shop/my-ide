mod common;

use std::path::Path;

use common::Project;
use git::{Kind, LineChange, Repository, line_changes};

#[test]
fn containing_repository() {
    let project = Project::new();
    let file = project.path("src/deep/main.rs");
    let repository = Repository::containing(&file).unwrap();
    assert_eq!(repository.root(), project.dir.path());
    assert!(Repository::containing(Path::new("/nowhere/a.rs")).is_none());
}

#[test]
fn chosen_changes() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.write("b.txt", "one\n");
    project.write("folder/new name 针.txt", "one\n");
    project.commit_all("First");
    assert_eq!(project.changes(), []);

    project.write("a.txt", "two\n");
    std::fs::remove_file(project.path("b.txt")).unwrap();
    project.write("[c]*.txt", "one\n");
    let expected = [
        ("[c]*.txt".to_string(), Kind::Added),
        ("a.txt".to_string(), Kind::Modified),
        ("b.txt".to_string(), Kind::Deleted),
    ];
    assert_eq!(project.changes(), expected);

    let mut chosen = project.repository.status().unwrap().changes;
    let left = chosen.remove(1);
    project.repository.commit("Second", &chosen).unwrap();
    assert_eq!(project.changes(), [(left.path, left.kind)]);

    let log = project.repository.log(10, None).unwrap();
    let subjects: Vec<_> = log.iter().map(|commit| &*commit.subject).collect();
    assert_eq!(subjects, ["Second", "First"]);
    let patch = project.repository.commit_patch(&log[0].id).unwrap();
    assert!(
        patch.contains("b.txt") && !patch.contains("a.txt"),
        "{patch}"
    );
}

#[test]
fn new_file_patch() {
    let project = Project::new();
    project.write("first.txt", "new\n");
    let patch = project.repository.patch().unwrap();
    assert!(
        patch.contains("+++ b/first.txt\n@@ -0,0 +1 @@\n+new"),
        "{patch}"
    );

    project.commit_all("First");
    project.write("first.txt", "changed\n");
    project.write("second.txt", "new\n");
    let patch = project.repository.patch().unwrap();
    assert!(patch.contains("-new\n+changed"), "{patch}");
    assert!(patch.contains("+++ b/second.txt"), "{patch}");
    // The index itself has to stay as it was.
    assert_eq!(project.changes()[1], ("second.txt".into(), Kind::Added));
    assert!(!project.repository.status().unwrap().changes.is_empty());
}

#[test]
fn committed_text() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.commit_all("First");
    project.write("a.txt", "two\n");
    project.write("b.txt", "one\n");
    let committed = |name| project.repository.committed(&project.path(name));
    assert_eq!(committed("a.txt").as_deref(), Some("one\n"));
    assert_eq!(committed("b.txt"), None);
}

#[test]
fn changed_lines() {
    let changes = line_changes("a\nb\nc\nd\n", "a\nB\nc\nnew\n");
    let modified = |lines| LineChange {
        lines,
        kind: Kind::Modified,
    };
    assert_eq!(changes, [modified(1..2), modified(3..4)]);
    let deleted = LineChange {
        lines: 1..1,
        kind: Kind::Deleted,
    };
    assert_eq!(line_changes("a\nb\nc\n", "a\nc\n"), [deleted]);
}

#[test]
fn commit_messages() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.commit_all("First\n\nWhy it was made.\nIn two lines.");
    project.write("b.txt", "one\n");
    project.commit_all("Second");
    let log = |file| project.repository.log(10, file).unwrap();
    let [second, first] = &log(None)[..] else {
        panic!("{:?}", log(None));
    };
    assert_eq!((&*second.body, &*second.refs), ("", "HEAD -> main"));
    assert_eq!(first.subject, "First");
    assert_eq!(first.body, "Why it was made.\nIn two lines.");

    let renamed = std::fs::rename(project.path("a.txt"), project.path("c.txt"));
    renamed.unwrap();
    project.commit_all("Third");
    let of_file = log(Some(Path::new("c.txt")));
    let subjects: Vec<_> = of_file.iter().map(|commit| &*commit.subject).collect();
    assert_eq!(subjects, ["Third", "First"]);
}

#[test]
fn undone_commit() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.commit_all("First");
    assert!(project.repository.undo_commit().is_err());
    project.write("a.txt", "two\n");
    project.commit_all("Second\n\nWhy.");
    assert_eq!(project.repository.undo_commit().unwrap(), "Second\n\nWhy.");
    assert_eq!(project.changes(), [("a.txt".into(), Kind::Modified)]);
    assert_eq!(project.repository.log(10, None).unwrap().len(), 1);
}

#[test]
fn discarded_changes() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.write("b.txt", "one\n");
    project.write("c.txt", "one\n");
    project.commit_all("First");
    project.write("a.txt", "two\n");
    std::fs::remove_file(project.path("b.txt")).unwrap();
    project.write("c.txt", "two\n");
    project.write("new.txt", "new\n");
    let mut changes = project.repository.status().unwrap().changes;
    let kept = changes.remove(2);
    project.repository.discard(&changes).unwrap();
    assert_eq!(project.changes(), [(kept.path, kept.kind)]);
    assert_eq!(project.read("a.txt") + &project.read("b.txt"), "one\none\n");
    assert!(!project.path("new.txt").exists());
}

#[test]
fn stashes() {
    let project = Project::new();
    project.write("a.txt", "one\n");
    project.commit_all("First");
    project.write("a.txt", "two\n");
    project.write("new.txt", "new\n");
    project.repository.stash().unwrap();
    assert_eq!(project.changes(), []);

    let stashes = project.repository.stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    project.repository.restore_stash(&stashes[0].id).unwrap();
    assert_eq!(project.changes().len(), 2);
    assert_eq!(project.repository.stashes().unwrap(), []);
}
