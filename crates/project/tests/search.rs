mod common;

use common::repository;
use project::{LINE_LIMIT, search};

#[test]
fn smart_case() {
    let folder = repository(&[
        (".gitignore", "target/\n"),
        ("target/out.rs", "needle"),
        ("b.rs", "one\r\n  let Needle = needle;\n\nneedle 针\n"),
        ("a/c.rs", "// NEEDLE"),
    ]);
    std::fs::write(folder.path().join("image.png"), b"\xff\xfeneedle").unwrap();
    let search = |query| search(folder.path(), query, || true).unwrap();

    let found = search("needle");
    let paths: Vec<_> = found.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["a/c.rs", "b.rs"]);
    let lines = found[1].lines.iter();
    let lines: Vec<_> = lines
        .map(|line| (line.number, line.text.as_str(), line.range.clone()))
        .collect();
    assert_eq!(
        lines,
        [
            (2, "let Needle = needle;", 11..17),
            (4, "needle 针", 29..35)
        ]
    );
    assert_eq!(search("Needle").len(), 1);
    assert_eq!(search("a.b("), []);
}

#[test]
fn long_lines() {
    let text = format!("  a针\r\n{}needle{}\n", "针".repeat(500), "x".repeat(500));
    let folder = repository(&[("min.js", &text)]);
    let search = |query| search(folder.path(), query, || true).unwrap();
    let line = &search("needle")[0].lines[0];
    assert_eq!(line.number, 2);
    assert_eq!(&line.text[line.found.clone()], "needle");
    assert_eq!(&text[line.range.clone()], "needle");
    assert!(line.text.len() <= 240);
    assert_eq!(line.found.start, 60);
    let line = &search("a针")[0].lines[0];
    assert_eq!((line.text.as_str(), line.found.clone()), ("a针", 0..4));
}

#[test]
fn line_limit() {
    let folder = repository(&[
        ("a.txt", &"needle\n".repeat(LINE_LIMIT - 1)),
        ("b.txt", &"needle\n".repeat(LINE_LIMIT)),
    ]);
    let found = search(folder.path(), "needle", || true).unwrap();
    let count: usize = found.iter().map(|file| file.lines.len()).sum();
    assert_eq!(count, LINE_LIMIT);
}

#[test]
fn cancellation() {
    let folder = repository(&[("a.txt", "needle")]);
    assert_eq!(search(folder.path(), "needle", || false).unwrap(), []);
}
