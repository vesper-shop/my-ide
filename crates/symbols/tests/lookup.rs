use std::path::PathBuf;

use project::FileMatches;
use symbols::{Places, Reference};
use tempfile::TempDir;

fn folder() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text| std::fs::write(folder.path().join(name), text).unwrap();
    write("a.rs", "pub fn open(path: &str) { path; }\n// open\n");
    write("b.rs", "fn main() { open(\"a\"); new(); }\nfn new() {}\n");
    write("c.rs", "fn new() {}\n");
    write("open.txt", "open");
    folder
}

/// The name before `|` in the text of a file.
fn reference(folder: &TempDir, file: &str, text: &str) -> Reference {
    Reference {
        root: folder.path().into(),
        file: PathBuf::from(file),
        text: text.replace('|', ""),
        offset: text.find('|').unwrap(),
    }
}

fn places(found: &[FileMatches]) -> Vec<(&str, usize)> {
    let lines = found
        .iter()
        .flat_map(|file| file.lines.iter().map(|line| (&*file.path, line.number)));
    lines.collect()
}

#[test]
fn declarations() {
    let folder = folder();
    let text = "fn main() { open|(\"a\"); }\nfn new() {}\n";
    let found = reference(&folder, "b.rs", text)
        .declarations(&|| true)
        .unwrap();
    assert_eq!(found.name, "open");
    let Places::Declarations(found) = found.places else {
        panic!("found uses")
    };
    assert_eq!(places(&found), [("a.rs", 1)]);

    let text = "fn main() { new|(); }\n\nfn new() {}\n";
    let found = reference(&folder, "c.rs", text)
        .declarations(&|| true)
        .unwrap();
    let Places::Declarations(found) = found.places else {
        panic!("found uses")
    };
    assert_eq!(places(&found), [("c.rs", 3), ("b.rs", 2)]);
}

#[test]
fn declaration_uses() {
    let folder = folder();
    let text = "pub fn open|(path: &str) { path; }\n// open\n";
    let found = reference(&folder, "a.rs", text)
        .declarations(&|| true)
        .unwrap();
    let Places::Uses(found) = found.places else {
        panic!("found declarations")
    };
    assert_eq!(places(&found), [("a.rs", 1), ("b.rs", 1)]);
}

#[test]
fn variables() {
    let folder = folder();
    let text = "fn a(path: &str) {\n path|;\n}\nfn b(path: &str) {}\n";
    let reference = reference(&folder, "a.rs", text);
    let Places::Declarations(found) = reference.declarations(&|| true).unwrap().places else {
        panic!("found uses")
    };
    assert_eq!(places(&found), [("a.rs", 1)]);
    let Places::Uses(found) = reference.uses(&|| true).unwrap().places else {
        panic!("found declarations")
    };
    assert_eq!(places(&found), [("a.rs", 1), ("a.rs", 2)]);
}
