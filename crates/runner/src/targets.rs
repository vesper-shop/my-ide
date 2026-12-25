use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::value::RawValue;

const MANIFESTS: [&str; 6] = [
    "mise.toml",
    "package.json",
    "Makefile",
    "src/main.rs",
    "main.go",
    "main.py",
];

// The installer for Windows has no `python3`.
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub name: String,
    pub file: PathBuf,
    /// Counted from zero.
    pub line: usize,
    pub command: Vec<String>,
    pub folder: PathBuf,
}

pub fn project_targets(root: &Path) -> Vec<Target> {
    let files = MANIFESTS.iter().map(|name| root.join(name));
    files
        .filter_map(|file| {
            let text = std::fs::read_to_string(&file).ok()?;
            Some(targets(&file, &text))
        })
        .flatten()
        .collect()
}

pub fn targets(file: &Path, text: &str) -> Vec<Target> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Vec::new();
    };
    let name = name.to_string_lossy();
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    let (folder, found) = match (name.as_ref(), extension) {
        ("mise.toml", _) => (folder, mise_tasks(text)),
        ("package.json", _) => (folder, package_scripts(folder, text)),
        ("Makefile", _) => (folder, make_targets(text)),
        (_, Some("rs")) => match file
            .ancestors()
            .find(|dir| dir.join("Cargo.toml").is_file())
        {
            Some(package) => (package, rust_functions(package, file, text)),
            None => return Vec::new(),
        },
        (_, Some("go")) => (folder, go_functions(folder, &name, text)),
        _ => (folder, script(&name, text)),
    };
    let targets = found.into_iter().map(|(line, name, command)| Target {
        name,
        file: file.into(),
        line,
        command: command.into_iter().map(String::from).collect(),
        folder: folder.to_path_buf(),
    });
    targets.collect()
}

type Found<'a> = Vec<(usize, String, Vec<&'a str>)>;

fn mise_tasks(text: &str) -> Found<'_> {
    let tasks = text.lines().enumerate().filter_map(|(i, line)| {
        let key = line.trim_end().strip_prefix("[tasks.")?.strip_suffix(']')?;
        let name = key.trim_matches('"');
        // An unquoted dot starts a table inside the task.
        let is_task = name != key || !name.contains('.');
        is_task.then(|| (i, name.to_string(), vec!["mise", "run", name]))
    });
    tasks.collect()
}

type Fields<'a> = HashMap<&'a str, &'a RawValue>;

fn package_scripts<'a>(folder: &Path, text: &'a str) -> Found<'a> {
    let managers = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lock", "bun"),
        ("package-lock.json", "npm"),
    ];
    // A package of a workspace has its lock file further up.
    let locked = folder.ancestors().find_map(|dir| {
        let mut managers = managers.iter();
        managers.find(|(lock, _)| dir.join(lock).is_file())
    });
    let manager = locked.map_or("npm", |(_, manager)| manager);
    // What is being edited is not always JSON.
    let fields: Fields = serde_json::from_str(text).unwrap_or_default();
    let scripts = fields.get("scripts").map_or("{}", |scripts| scripts.get());
    let scripts: Fields = serde_json::from_str(scripts).unwrap_or_default();
    let mut names: Vec<_> = scripts.into_keys().collect();
    // The names are parts of the text, so their addresses are in its order.
    names.sort_by_key(|name| name.as_ptr());
    let scripts = names.into_iter().map(|name| {
        let before = &text[..name.as_ptr().addr() - text.as_ptr().addr()];
        let line = before.matches('\n').count();
        (line, name.to_string(), vec![manager, "run", name])
    });
    scripts.collect()
}

fn make_targets(text: &str) -> Found<'_> {
    let targets = text.lines().enumerate().filter_map(|(i, line)| {
        let (name, rest) = line.split_once(':')?;
        let is_name = |c: char| c.is_alphanumeric() || "_-/.".contains(c);
        let is_target = name.starts_with(char::is_alphanumeric)
            && name.chars().all(is_name)
            && !rest.trim_start_matches(':').starts_with('=');
        is_target.then(|| (i, name.to_string(), vec!["make", name]))
    });
    targets.collect()
}

fn rust_functions<'a>(package: &Path, file: &'a Path, text: &'a str) -> Found<'a> {
    let mut found = Vec::new();
    let mut is_test = false;
    for (i, line) in text.lines().enumerate() {
        if let Some(attribute) = line.trim_start().strip_prefix("#[") {
            let path = attribute.split(['(', ']']).next();
            is_test |= path.is_some_and(|path| path == "test" || path.ends_with("::test"));
        } else if let Some(name) = rust_function(line) {
            if is_test {
                found.push((i, name.to_string(), vec!["cargo", "test", name]));
            } else if line.trim_start() == line
                && name == "main"
                && let Some(mut command) = rust_binary(package, file)
                && let Some(name) = package.file_name()
            {
                let name = command.last().map_or(name.to_string_lossy(), |&n| n.into());
                let name = name.into_owned();
                command.splice(0..0, ["cargo", "run"]);
                found.push((i, name, command));
            }
            is_test = false;
        }
    }
    found
}

fn rust_function(line: &str) -> Option<&str> {
    let (qualifiers, rest) = line.split_once("fn ")?;
    let is_qualifier = |word: &str| {
        matches!(word, "async" | "const" | "unsafe" | "pub") || word.starts_with("pub(")
    };
    let is_function = qualifiers.split_whitespace().all(is_qualifier);
    let name = rest.split(['(', '<']).next()?;
    is_function.then_some(name)
}

/// How Cargo names the binary whose `main` is in `file`, with nothing for the package's own.
fn rust_binary<'a>(package: &Path, file: &'a Path) -> Option<Vec<&'a str>> {
    let path: Option<Vec<_>> = file
        .strip_prefix(package)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect();
    match path?.as_slice() {
        ["src", "main.rs"] => Some(Vec::new()),
        ["src", "bin", name] => Some(vec!["--bin", name.strip_suffix(".rs")?]),
        ["src", "bin", name, "main.rs"] => Some(vec!["--bin", name]),
        ["examples", name] => Some(vec!["--example", name.strip_suffix(".rs")?]),
        ["examples", name, "main.rs"] => Some(vec!["--example", name]),
        _ => None,
    }
}

fn go_functions<'a>(folder: &Path, file: &str, text: &'a str) -> Found<'a> {
    let functions = text.lines().enumerate().filter_map(|(i, line)| {
        let (name, _) = line.strip_prefix("func ")?.split_once('(')?;
        if name == "main" {
            let folder = folder.file_name()?.to_string_lossy();
            Some((i, folder.into_owned(), vec!["go", "run", "."]))
        } else if name.starts_with("Test") && file.ends_with("_test.go") {
            Some((i, name.to_string(), vec!["go", "test", "-run", name, "."]))
        } else {
            None
        }
    });
    functions.collect()
}

fn script<'a>(file: &'a str, text: &'a str) -> Found<'a> {
    let mut lines = text.lines().enumerate();
    let command = match lines.next() {
        Some((_, first)) if first.starts_with("#!") => {
            let words = first["#!".len()..].split_whitespace();
            let words = words.filter(|word| !matches!(*word, "/usr/bin/env" | "-S"));
            Some((0, words.collect()))
        }
        _ if file.ends_with(".py") => text
            .lines()
            .position(|line| line.starts_with("if __name__ =="))
            .map(|line| (line, vec![PYTHON])),
        _ => None,
    };
    let command = command.map(|(line, mut command): (_, Vec<_>)| {
        command.push(file);
        (line, file.to_string(), command)
    });
    command.into_iter().collect()
}
