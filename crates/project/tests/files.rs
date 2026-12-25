mod common;

use common::repository;

#[test]
fn entry_order() {
    let folder = repository(&[
        ("src/main.rs", ""),
        ("Zed.md", ""),
        ("apps/a.rs", ""),
        (".env", ""),
        ("build.rs", ""),
        (".DS_Store", ""),
    ]);
    let entries = project::entries(folder.path()).unwrap();
    let names: Vec<_> = entries.into_iter().map(|entry| entry.name).collect();
    assert_eq!(names, ["apps", "src", ".env", "build.rs", "Zed.md"]);
    assert!(project::entries(&folder.path().join("missing")).is_err());
}

#[test]
fn ignored_files() {
    let folder = repository(&[
        (".gitignore", "target/\n"),
        (".git/config", ""),
        ("target/out.rs", ""),
        ("src/main.rs", ""),
        (".github/ci.yml", ""),
    ]);
    assert_eq!(
        project::files(folder.path()),
        [".github/ci.yml", ".gitignore", "src/main.rs"]
    );
    let entries = project::entries(folder.path()).unwrap();
    let ignored = entries.iter().filter(|entry| entry.is_ignored);
    let ignored: Vec<_> = ignored.map(|entry| entry.name.as_str()).collect();
    assert_eq!(ignored, ["target"]);
}

#[cfg(unix)]
#[test]
fn links() {
    let folder = repository(&[("AGENTS.md", ""), ("src/main.rs", "")]);
    for (target, link) in [
        ("AGENTS.md", "CLAUDE.md"),
        ("src", "linked"),
        ("missing", "broken"),
    ] {
        std::os::unix::fs::symlink(target, folder.path().join(link)).unwrap();
    }
    assert_eq!(
        project::files(folder.path()),
        ["AGENTS.md", "CLAUDE.md", "src/main.rs"]
    );
    let entries = project::entries(&folder.path().join("linked")).unwrap();
    let names: Vec<_> = entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.is_ignored))
        .collect();
    assert_eq!(names, [("main.rs", false)]);
}

#[test]
fn fuzzy_ranking() {
    let files = ["docs/workspace.md", "src/workspace/tree.rs", "src/tree.rs"].map(String::from);
    let matching = |query, limit| project::matching(&files, query, limit);
    assert_eq!(matching("src tree", 1), ["src/tree.rs"]);
    assert_eq!(matching("wstree", 9), ["src/workspace/tree.rs"]);
    assert_eq!(matching("", 2), files[..2]);
}
