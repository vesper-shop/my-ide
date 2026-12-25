mod app;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use self::app::App;

const MAIN: &str = "fn main() {\n    let n = 1;\n    needle(n);\n}\n";

struct Project {
    home: TempDir,
    root: PathBuf,
    main: PathBuf,
}

impl Project {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().canonicalize().unwrap().join("project");
        let main = root.join("src").join("main.rs");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();
        std::fs::write(root.join("README.md"), "# Project\n").unwrap();
        std::fs::write(&main, MAIN).unwrap();
        Self { home, root, main }
    }
}

/// Saving goes on after the key is handled.
fn saved(app: &mut App, file: &Path, expected: &str) {
    app.send("key secondary-s");
    let started = Instant::now();
    loop {
        let text = std::fs::read_to_string(file).unwrap();
        if text == expected {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "{text}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn file_edit() {
    let project = Project::new();
    let mut app = App::launch(project.home.path(), &[&project.main]);
    app.element("role:tab label:main.rs");
    assert_eq!(app.title(), "project");
    app.send("type //针");
    saved(&mut app, &project.main, &format!("//针{MAIN}"));
    app.quit();
}

#[test]
fn go_to_line() {
    let project = Project::new();
    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:treeitem label:README.md");
    app.send("key secondary-shift-o");
    app.send("type main:2");
    app.element("role:listboxoption label:src/main.rs");
    app.send("key enter");
    app.element("role:tab label:main.rs");
    app.send("type //");
    let text = MAIN.replace("    let", "//    let");
    saved(&mut app, &project.main, &text);
    app.quit();
}

#[test]
fn folder_search() {
    let project = Project::new();
    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:treeitem label:src");
    app.send("key secondary-shift-f");
    app.send("type needle");
    app.element("role:listboxoption label:needle(n);");
    app.send("key enter");
    app.element("role:tab label:main.rs");
    app.send("type thread");
    saved(&mut app, &project.main, &MAIN.replace("needle", "thread"));
    app.quit();
}

#[test]
fn declaration() {
    let project = Project::new();
    let needle = project.root.join("src").join("needle.rs");
    std::fs::write(&needle, "\npub fn needle(n: u8) {}\n").unwrap();
    let mut app = App::launch(project.home.path(), &[&project.main]);
    app.element("role:tab label:main.rs");
    app.send("key down down right right right right right secondary-b");
    app.element("role:tab label:needle.rs");
    app.send("type re");
    saved(&mut app, &needle, "\npub fn reneedle(n: u8) {}\n");
    app.quit();
}

#[test]
fn recent_folder() {
    let project = Project::new();
    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:treeitem label:src");
    app.quit();

    let mut app = App::launch(project.home.path(), &[]);
    assert_eq!(app.title(), "IDE");
    app.element("role:button label:project");
    app.send("click role:button label:project");
    app.element("role:treeitem label:src");
    assert_eq!(app.title(), "project");
    app.quit();
}

#[test]
fn run_and_stop() {
    let project = Project::new();
    std::fs::write(
        project.root.join("mise.toml"),
        "[tasks.dev]\nrun = \"dev\"\n",
    )
    .unwrap();
    let script = project.root.join("serve.sh");
    std::fs::write(&script, "#!/bin/sh\npwd\nsleep 60\n").unwrap();
    let mut app = App::launch(project.home.path(), &[&script]);
    app.element("role:tab label:serve.sh");
    app.send("click role:button label:dev");
    app.element("role:menuitem label:serve.sh");
    app.send("click role:menuitem label:serve.sh");
    app.element("role:button label:serve.sh");
    app.send("click role:button label:Run");
    app.element("role:button label:Stop");
    let folder = project.root.display().to_string();
    while app.element("label:Output")["value"] != format!("{folder}\n") {}
    app.send("key secondary-f2");
    app.element("role:button label:Run");
    app.quit();
}

#[test]
fn missing_path() {
    let project = Project::new();
    let missing = project.root.join("missing.rs");
    let mut app = App::launch(project.home.path(), &[&missing]);
    app.element("role:button label:Open…");
    app.quit();
}

#[test]
fn system_appearance() {
    let project = Project::new();
    // An open file has a caret, which blinks.
    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:treeitem label:src");
    let image = project.home.path().join("window.png");
    app.send("appearance light");
    let light = app.screenshot(&image);
    app.send("appearance dark");
    let dark = app.screenshot(&image);
    app.send("appearance light");
    assert!(light != dark);
    assert!(app.screenshot(&image) == light);
    app.quit();
}
