use std::path::Path;

use symbols::Source;

/// The variable `name` that is used last, as its declaration's text from there to the end of the line.
fn variable<'a>(file: &str, text: &'a str, last: &str) -> Option<&'a str> {
    let source = Source::parse(Path::new(file), text).unwrap();
    let range = source.name_at(text.rfind(last).unwrap()).unwrap();
    let start = source.variable(&range)?.start;
    text[start..].lines().next()
}

fn declarations<'a>(file: &str, text: &'a str) -> Vec<&'a str> {
    let source = Source::parse(Path::new(file), text).unwrap();
    let declared = source.declarations().iter();
    declared.map(|range| source.text(range)).collect()
}

#[test]
fn rust() {
    let text = r#"
struct Jump { path: String }
enum Place { Line(usize) }
const LIMIT: usize = 5;
impl Jump {
    fn open(&self, path: &str) {
        let path = path.trim();
        if let Some(line) = find(path) { self.path; go(line) }
    }
}
"#;
    assert_eq!(
        declarations("a.rs", text),
        ["Jump", "path", "Place", "Line", "LIMIT", "open"]
    );
    assert_eq!(
        variable("a.rs", text, "path) {"),
        Some("path = path.trim();")
    );
    assert_eq!(variable("a.rs", text, "path; go"), None);
    assert!(
        variable("a.rs", text, "line) }")
            .unwrap()
            .starts_with("line) = find")
    );
}

#[test]
fn typescript() {
    let text = r#"
export const limit = 5;
interface Jump { path: string }
type Place = number;
class Tabs { current = 0; open({ path }: Jump, place?: Place) { return go(path, place) } }
export function Bar(props: Jump) {
  const [open, setOpen] = useState(false);
  return <Tab label={props.path} onClick={() => setOpen(!open)} />;
}
"#;
    let expected = [
        "limit", "Jump", "path", "Place", "Tabs", "current", "open", "Bar",
    ];
    assert_eq!(declarations("a.tsx", text), expected);
    assert!(
        variable("a.tsx", text, "path, place")
            .unwrap()
            .starts_with("path }: Jump")
    );
    assert!(
        variable("a.tsx", text, "open)}")
            .unwrap()
            .starts_with("open, setOpen")
    );
    assert_eq!(variable("a.tsx", text, "path} on"), None);
}

#[test]
fn python() {
    let text = "LIMIT = 5\nclass Tabs:\n    current = 0\n    def open(self, path, *rest):\n        for name in rest: go(name, path=path, at=self.path)\n";
    assert_eq!(
        declarations("a.py", text),
        ["LIMIT", "Tabs", "current", "open"]
    );
    assert!(
        variable("a.py", text, "path, at")
            .unwrap()
            .starts_with("path, *rest")
    );
    assert_eq!(variable("a.py", text, "path)"), None);
}

#[test]
fn go() {
    let text = "package a\nvar Limit = 5\ntype Tabs struct{ path string }\nfunc (t *Tabs) Open(path string) {\n\tname, err := find(path)\n\tgo t.open(name, err, t.path)\n}\n";
    assert_eq!(
        declarations("a.go", text),
        ["Limit", "Tabs", "path", "Open"]
    );
    assert!(
        variable("a.go", text, "err, t")
            .unwrap()
            .starts_with("err := find")
    );
    assert_eq!(variable("a.go", text, "path)"), None);
}

#[test]
fn c() {
    let text = "#define LIMIT 5\nstruct tab { char *path; };\nint find(int);\nstatic struct tab *open(const char *path)\n{\n\tint count = LIMIT;\n\treturn find(path, count);\n}\n";
    assert_eq!(declarations("a.c", text), ["LIMIT", "tab", "path", "open"]);
    assert!(
        variable("a.c", text, "path, count")
            .unwrap()
            .starts_with("path)")
    );
    assert!(
        variable("a.c", text, "count)")
            .unwrap()
            .starts_with("count = LIMIT")
    );
}

/// The lines, counted from one, with uses of what the last `name` in `text` stands for.
fn uses(file: &str, text: &str, name: &str) -> Vec<usize> {
    let source = Source::parse(Path::new(file), text).unwrap();
    let range = source.name_at(text.rfind(name).unwrap()).unwrap();
    let uses = source.name_uses(&range).into_iter();
    uses.map(|range| text[..range.start].lines().count())
        .collect()
}

#[test]
fn shadowed_variables() {
    let text = "fn open(path: &str) {
    let path = path.trim();
    if let Some(path) = path.get(1..) {
        let find = |path| path;
        self.path(path);
    }
}
fn path() { path }
";
    let source = Source::parse(Path::new("a.rs"), text).unwrap();
    let declared = |name: &str| {
        let range = source.name_at(text.find(name).unwrap()).unwrap();
        let declared = source.variable(&range).unwrap();
        text[..declared.start].lines().count()
    };
    assert_eq!(declared("path.trim"), 1);
    assert_eq!(declared("path.get"), 2);
    assert_eq!(declared("path;"), 4);
    assert_eq!(declared("path);"), 3);
    assert_eq!(uses("a.rs", text, "path);"), [1, 2, 2, 3, 3, 5]);
    assert_eq!(uses("a.rs", text, "path }"), [5, 8, 8]);

    let text = "def open(path):\n    path = path.strip()\n    return path\n";
    assert_eq!(variable("a.py", text, "path.strip"), Some("path):"));
    assert_eq!(variable("a.py", text, "path"), Some("path = path.strip()"));
}

#[test]
fn svelte_markup() {
    let text =
        "<script lang=\"ts\">\n  let count = 0; // count\n</script>\n<button>{count}</button>\n";
    let source = Source::parse(Path::new("a.svelte"), text).unwrap();
    assert_eq!(declarations("a.svelte", text), ["count"]);
    assert_eq!(source.uses("count").len(), 2);
}

#[test]
fn comments_and_strings() {
    let text = "fn open() {} // open\nfn reopen() { log(\"open\"); open() }\n";
    let source = Source::parse(Path::new("a.rs"), text).unwrap();
    assert_eq!(source.uses("open"), [3..7, 48..52]);
    assert_eq!(source.name_at(7), Some(3..7));
    assert_eq!(source.name_at(0), None);
    assert_eq!(source.name_at(17), None);
}

#[test]
fn unknown_language() {
    assert!(Source::parse(Path::new("notes.txt"), "text").is_none());
}
