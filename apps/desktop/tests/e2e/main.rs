mod app;

use std::path::{Path, PathBuf};
use std::process::Command;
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
fn markdown_scroll() {
    let project = Project::new();
    let guide = project.root.join("guide.md");
    let parts = (1..=50).map(|part| format!("## Part {part}\n\nText\n\n"));
    std::fs::write(&guide, parts.collect::<String>()).unwrap();
    let mut app = App::launch(project.home.path(), &[&guide]);
    app.element("role:tab label:guide.md");
    app.send("scroll 600 400 0 -40 lines");
    app.send("key secondary-/");
    app.send("type Top");
    let text = app.element("role:multilinetextinput")["value"].to_string();
    assert!(text.find("Top") > text.find("Part 5"), "{text}");
    app.quit();
}

// On Windows, the tests share the list of recent folders.
#[cfg(not(windows))]
#[test]
fn recent_folder() {
    let project = Project::new();
    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:treeitem label:src");
    app.quit();

    let mut app = App::launch(project.home.path(), &[]);
    app.element("role:button label:project");
    app.send("click role:button label:project");
    app.element("role:treeitem label:src");
    app.quit();
}

#[cfg(unix)]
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
fn commit_and_history() {
    let project = Project::new();
    let root = project.root.clone();
    let git = move |arguments: &[&str]| {
        let mut command = Command::new("git");
        let output = command.args(arguments).current_dir(&root).output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    std::fs::remove_dir(project.root.join(".git")).unwrap();
    git(&["init", "--quiet", "--initial-branch=main"]);
    git(&["config", "user.name", "Someone"]);
    git(&["config", "user.email", "someone@example.com"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["config", "core.hooksPath", "/dev/null"]);
    git(&["add", "README.md"]);
    git(&["commit", "--quiet", "--message=First"]);

    let mut app = App::launch(project.home.path(), &[&project.root]);
    app.element("role:button label:'Switch branch'");
    app.send("key secondary-k");
    app.element("role:checkbox label:'Commit src/main.rs'");
    app.send("type Second");
    app.send("key secondary-enter");
    app.send("key secondary-9");
    app.element("label:Second");
    app.element("label:src/main.rs");
    app.send("key down");
    app.element("label:README.md");
    assert_eq!(git(&["log", "--format=%s"]), "Second\nFirst\n");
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

// The driver takes no screenshots on Linux.
#[cfg(not(target_os = "linux"))]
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
