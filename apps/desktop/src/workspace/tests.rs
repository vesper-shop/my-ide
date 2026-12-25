use std::path::PathBuf;
use std::time::{Duration, Instant};

use core::prelude::v1::test;
use gpui_kit::component::WindowExt;
use gpui_kit::component::input::{GutterColumn, InputHitArea};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::*;
use tempfile::TempDir;

use super::output::Output;
use super::tabs::Tabs;
use super::{Folder, Recent, Workspace};
use crate::{actions, theme, windows};

struct Ide<'a> {
    _dir: TempDir,
    root: PathBuf,
    window: AnyWindowHandle,
    workspace: Entity<Workspace>,
    cx: &'a mut TestAppContext,
}

impl<'a> Ide<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        // Paths are resolved when opened, and macOS keeps temporary files behind a link.
        let root = dir.path().canonicalize().unwrap().join("project");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("README.md"), "# Project\n").unwrap();
        std::fs::write(root.join("notes.txt"), "Notes\n").unwrap();
        std::fs::write(
            root.join("src/main.rs"),
            "fn main() {\n    let 针 = 1;\n    needle();\n}\n",
        )
        .unwrap();
        let recent = Recent::new(dir.path().join("recent.json"));
        // Programs print from threads of their own.
        cx.executor().allow_parking();
        let created = cx.update(|cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            actions::init(cx);
            windows::init(recent, cx);
            windows::create(cx)
        });
        let (window, workspace) = cx.foreground_executor().block_test(created).unwrap();
        let mut ide = Self {
            _dir: dir,
            root,
            window,
            workspace,
            cx,
        };
        ide.open("");
        ide
    }

    fn open(&mut self, path: &str) {
        let paths = vec![self.root.join(path)];
        self.cx.update(|cx| windows::open(paths, cx)).detach();
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..2 {
            self.cx.executor().advance_clock(Duration::from_millis(200));
            self.cx.run_until_parked();
            self.update(|window, cx| window.render_frame(cx));
        }
    }

    fn update<R>(&mut self, update: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| update(window, cx))
            .unwrap()
    }

    fn press(&mut self, key: &str) {
        self.update(|window, cx| window.press(key, cx));
        self.settle();
    }

    fn input(&mut self, text: &str) {
        self.update(|window, cx| window.input(text, cx));
        self.settle();
    }

    fn click(&mut self, label: &str) {
        self.update(|window, cx| {
            let center = window.find_by_label(label).bounds().center();
            window.drag(center, center, cx);
        });
        self.settle();
    }

    fn reactivate(&mut self) {
        let other = self.cx.update(windows::create);
        let (other, _) = self.cx.foreground_executor().block_test(other).unwrap();
        self.cx
            .update_window(other, |_, window, _| window.activate_window())
            .unwrap();
        self.settle();
        self.update(|window, _| window.activate_window());
        self.settle();
    }

    fn init_repository(&mut self) {
        self.git(&["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "Someone"),
            ("user.email", "someone@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            self.git(&["config", key, value]);
        }
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--message=First"]);
        self.reactivate();
    }

    fn action(&mut self, action: impl Action) {
        self.update(|window, cx| window.dispatch_action(Box::new(action), cx));
        self.settle();
    }

    fn git(&self, arguments: &[&str]) -> String {
        let mut command = std::process::Command::new("git");
        let output = command.args(arguments).current_dir(&self.root).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn answer(&mut self, answer: &str) {
        assert!(self.cx.has_pending_prompt());
        self.cx.simulate_prompt_answer(answer);
        self.settle();
    }

    fn folder(&mut self) -> Option<Entity<Folder>> {
        let workspace = self.workspace.clone();
        self.cx
            .update(|cx| workspace.read(cx).folders.last().cloned())
    }

    fn shown_root(&mut self) -> PathBuf {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| folder.read(cx).root().to_owned())
    }

    fn tabs(&mut self) -> Option<Entity<Tabs>> {
        let folder = self.folder()?;
        Some(self.cx.update(|cx| folder.read(cx).tabs.clone()))
    }

    fn output(&mut self) -> Entity<Output> {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| folder.read(cx).output.clone())
    }

    fn has(&mut self, label: &str) -> bool {
        self.update(|window, _| !window.find_all_by_label(label).is_empty())
    }

    fn caret(&mut self, text: &str) {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let state = tabs.read(cx).current(cx).unwrap().state().clone();
            state.update(cx, |state, cx| {
                let offset = state.value().find(text).unwrap();
                state.set_selected_range(offset..offset, cx);
            });
        });
        self.settle();
    }

    /// Clicks the first `text` in the file in front while ⌘ is down.
    fn follow(&mut self, text: &str) {
        let tabs = self.tabs().unwrap();
        let position = self.update(|window, cx| {
            window.activate_window();
            let state = tabs.read(cx).current(cx).unwrap().state().read(cx);
            let start = state.value().find(text).unwrap();
            let bounds = state.range_to_bounds(&(start..start + 1)).unwrap();
            bounds.center()
        });
        self.settle();
        let modifiers = Modifiers::command();
        let moved = MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        };
        self.update(|window, cx| window.dispatch_event(PlatformInput::MouseMove(moved), cx));
        self.settle();
        let pressed = MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        };
        self.update(|window, cx| window.dispatch_event(PlatformInput::MouseDown(pressed), cx));
        self.settle();
    }

    fn repeated(&mut self) -> Vec<String> {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let editor = tabs.read(cx).current(cx).unwrap();
            let text = editor.state().read(cx).value();
            let marked = editor.marked_uses(cx).into_iter();
            marked.map(|range| text[range].to_string()).collect()
        })
    }

    fn changed(&mut self) -> Vec<String> {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let editor = tabs.read(cx).current(cx).unwrap();
            let text = editor.state().read(cx).value();
            let changed = editor.changed_lines(cx).into_iter();
            changed.map(|range| text[range].to_string()).collect()
        })
    }

    /// The files in the patch on the page.
    fn compared(&mut self) -> Vec<String> {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| {
            let patch = folder.read(cx).patch(cx).unwrap().read(cx);
            let files = patch.files(cx).iter();
            files.map(|file| file.path().to_string()).collect()
        })
    }

    /// Clicks the run icon beside a line, counted from zero.
    fn run_line(&mut self, line: usize) {
        let tabs = self.tabs().unwrap();
        self.update(|window, cx| {
            let state = tabs.read(cx).current(cx).unwrap().state().read(cx);
            let y = state.row_bounds(line).unwrap().center().y;
            let left = state.input_bounds().left();
            let mut places = (0..100).map(|x| point(left + px(x as f32), y));
            let place = places.find(|place| {
                state.hit_test(*place).is_some_and(|hit| {
                    let column = Some(GutterColumn::Icons);
                    matches!(hit.area, InputHitArea::Gutter { column: found, .. } if found == column)
                })
            });
            let place = place.unwrap();
            window.drag(place, place, cx);
        });
        self.settle();
    }

    /// Waits for the program, which runs outside the test's clock.
    fn program_output(&mut self, expected: &str) -> String {
        let output = self.output();
        let started = Instant::now();
        loop {
            let (status, text) = self.cx.update(|cx| {
                let output = output.read(cx);
                (output.status().to_string(), output.text(cx))
            });
            if status.contains(expected) {
                return text;
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "{status}: {text}"
            );
            std::thread::sleep(Duration::from_millis(10));
            self.settle();
        }
    }

    /// The file in front, relative to the folder, with its selected text and caret line.
    fn current(&mut self) -> Option<(String, String, u32)> {
        let (root, tabs) = (self.root.clone(), self.tabs()?);
        self.cx.update(|cx| {
            let editor = tabs.read(cx).current(cx)?;
            let path = editor.path().strip_prefix(&root).unwrap();
            let state = editor.state().read(cx);
            Some((
                path.display().to_string(),
                state.selected_value().to_string(),
                state.cursor_position().line + 1,
            ))
        })
    }

    fn text(&mut self) -> String {
        let tabs = self.tabs().unwrap();
        self.cx.update(|cx| {
            let editor = tabs.read(cx).current(cx).unwrap();
            editor.state().read(cx).text().to_string()
        })
    }

    fn unsaved(&mut self) -> usize {
        let workspace = self.workspace.clone();
        self.cx.update(|cx| workspace.read(cx).unsaved(cx))
    }
}

#[gpui_kit::test]
fn file_tree(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    assert_eq!(ide.current(), None);
    ide.click("README.md");
    assert_eq!(ide.current(), Some(("README.md".into(), "".into(), 1)));
    ide.click("src");
    ide.click("main.rs");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 1)));
    ide.press("ctrl-tab");
    assert_eq!(ide.current().unwrap().0, "README.md");
}

#[gpui_kit::test]
fn go_to_file(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.press("cmd-shift-o");
    ide.input("main:3");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 3)));

    ide.press("cmd-l");
    ide.input("2");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 2)));

    ide.press("cmd-shift-o");
    ide.press("escape");
    ide.input("x");
    assert_eq!(ide.unsaved(), 1);
}

#[gpui_kit::test]
fn text_search_fallback(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.click("Go to file");
    ide.input("needle");
    ide.press("enter");
    ide.press("enter");
    assert_eq!(
        ide.current(),
        Some(("src/main.rs".into(), "needle".into(), 3))
    );
}

#[gpui_kit::test]
fn project_switch(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let other = ide.root.with_file_name("other");
    std::fs::create_dir(&other).unwrap();
    let workspace = ide.workspace.clone();
    ide.cx
        .update(|cx| workspace.read(cx).recent.push(&other).unwrap());
    ide.open("notes.txt");
    ide.input("New ");

    ide.click("project");
    ide.input("other");
    ide.press("enter");
    assert_eq!(ide.shown_root(), other);
    assert_eq!(ide.unsaved(), 1);

    ide.press("cmd-alt-o");
    ide.input("project");
    ide.press("enter");
    assert_eq!(ide.shown_root(), ide.root);
    assert_eq!(ide.current().unwrap().0, "notes.txt");
    assert_eq!(ide.cx.windows().len(), 1);

    // A folder that another window has stays there.
    ide.open("src");
    ide.press("cmd-alt-o");
    ide.input("src");
    ide.press("enter");
    assert_eq!(ide.shown_root(), ide.root);
    assert_eq!(ide.cx.windows().len(), 2);
}

#[gpui_kit::test]
fn folder_search(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.click("README.md");
    ide.press("cmd-shift-f");
    ide.input("needle");
    ide.press("enter");
    assert_eq!(
        ide.current(),
        Some(("src/main.rs".into(), "needle".into(), 3))
    );

    // What is selected is searched for right away.
    ide.press("cmd-shift-f");
    ide.press("enter");
    assert_eq!(ide.current().unwrap().1, "needle");
}

#[gpui_kit::test]
fn unsaved_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.input("New ");
    assert_eq!(ide.unsaved(), 1);
    ide.press("cmd-w");
    ide.answer("Cancel");
    ide.press("cmd-q");
    ide.answer("Cancel");
    assert_eq!(ide.unsaved(), 1);

    ide.press("cmd-w");
    ide.answer("Save");
    assert_eq!(ide.current(), None);
    let saved = std::fs::read_to_string(ide.root.join("notes.txt")).unwrap();
    assert_eq!(saved, "New Notes\n");
}

#[gpui_kit::test]
fn external_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    let file = ide.root.join("notes.txt");

    std::fs::write(&file, "theirs\n").unwrap();
    ide.reactivate();
    assert_eq!(ide.text(), "theirs\n");
    assert_eq!(ide.unsaved(), 0);

    ide.input("mine ");
    std::fs::write(&file, "theirs again\n").unwrap();
    ide.reactivate();
    assert_eq!(ide.text(), "mine theirs\n");
    ide.press("cmd-s");
    ide.answer("Cancel");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs again\n");
    ide.press("cmd-s");
    ide.answer("Overwrite");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine theirs\n");
    assert_eq!(ide.unsaved(), 0);
}

#[gpui_kit::test]
fn window_per_folder(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("src/main.rs");
    assert_eq!(ide.cx.windows().len(), 1);
    ide.open("src");
    assert_eq!(ide.cx.windows().len(), 2);
    ide.open("src");
    assert_eq!(ide.cx.windows().len(), 2);
}

#[gpui_kit::test]
fn binary_file(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("image.png"), b"\x89PNG\xff").unwrap();
    ide.open("image.png");
    assert_eq!(ide.current(), None);
    assert_eq!(ide.update(|window, cx| window.notifications(cx).len()), 1);
}

#[gpui_kit::test]
fn start_page(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let created = ide.cx.update(windows::create);
    let created = ide.cx.foreground_executor().block_test(created).unwrap();
    (ide.window, ide.workspace) = created;
    ide.settle();
    assert!(ide.folder().is_none());
    ide.click("project");
    assert_eq!(ide.shown_root(), ide.root);

    let start = ide.cx.update(windows::create);
    let (start, _) = ide.cx.foreground_executor().block_test(start).unwrap();
    ide.window = start;
    ide.update(|window, cx| window.press("cmd-w", cx));
    ide.cx.run_until_parked();
    assert!(!ide.cx.windows().contains(&start));
}

#[gpui_kit::test]
fn same_file_names(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/README.md"), "").unwrap();
    ide.open("src/README.md");
    ide.press("cmd-1");
    assert!(ide.has("README.md"));
    ide.open("README.md");
    assert!(ide.has("README.md — src"));
    ide.press("ctrl-shift-tab");
    assert_eq!(ide.current().unwrap().0, "src/README.md");
}

#[gpui_kit::test]
fn sidebar_toggle(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    assert!(ide.has("src"));
    ide.press("cmd-1");
    assert!(!ide.has("src"));
    ide.click("Toggle sidebar");
    assert!(ide.has("src"));
}

#[gpui_kit::test]
fn discarded_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.input("New ");
    ide.press("cmd-w");
    ide.answer("Don't Save");
    assert_eq!(ide.current(), None);
    let saved = std::fs::read_to_string(ide.root.join("notes.txt")).unwrap();
    assert_eq!(saved, "Notes\n");
}

#[gpui_kit::test]
fn markdown(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("README.md");
    ide.input("x");
    assert_eq!(ide.unsaved(), 0);
    ide.press("cmd-/");
    ide.input("x");
    assert_eq!(ide.text(), "x# Project\n");
    ide.press("cmd-/");
    ide.input("x");
    assert_eq!(ide.text(), "x# Project\n");

    ide.click("Edit");
    ide.input("y");
    assert_eq!(ide.text(), "xy# Project\n");
    ide.click("Read");
    assert!(ide.has("Edit"));

    // A place to go to is one in the source.
    ide.press("cmd-l");
    ide.input("2");
    ide.press("enter");
    ide.input("x");
    assert_eq!(ide.text(), "xy# Project\nx");
}

#[gpui_kit::test]
fn git_commit(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.press("cmd-shift-k");
    assert_eq!(ide.update(|window, cx| window.notifications(cx).len()), 1);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Other notes\n").unwrap();
    ide.open("src/main.rs");
    ide.press("cmd-down");
    ide.input("// new");
    assert_eq!(ide.changed(), ["// new"]);
    ide.press("cmd-s");
    ide.press("cmd-k");
    ide.click("Commit notes.txt");
    ide.input("Second");
    ide.press("cmd-enter");
    ide.settle();
    assert_eq!(ide.git(&["log", "--format=%s"]), "Second\nFirst\n");
    assert_eq!(ide.git(&["diff", "--name-only"]), "notes.txt\n");

    ide.press("cmd-w");
    assert_eq!(ide.current().unwrap().0, "src/main.rs");
    assert!(ide.changed().is_empty());
}

#[gpui_kit::test]
fn git_history(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Second\n").unwrap();
    ide.git(&["commit", "--quiet", "--all", "--message=Second"]);
    std::fs::write(ide.root.join("README.md"), "# Other\n").unwrap();

    ide.press("cmd-9");
    ide.settle();
    assert!(ide.has("Uncommitted changes"));
    assert_eq!(ide.compared(), ["README.md"]);
    ide.press("down");
    assert_eq!(ide.compared(), ["notes.txt"]);
    ide.click("First");
    assert!(ide.compared().contains(&"src/main.rs".into()));
    ide.press("up");
    assert_eq!(ide.compared(), ["notes.txt"]);
    ide.input("first");
    assert!(!ide.has("Second"));

    ide.press("cmd-w");
    ide.open("src/main.rs");
    ide.press("cmd-alt-9");
    assert!(ide.has("First"));
    assert!(!ide.has("Second"));
    ide.press("cmd-alt-9");
    assert!(ide.has("notes.txt"));
}

#[gpui_kit::test]
fn git_conflict(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    let notes = ide.root.join("notes.txt");
    ide.press("ctrl-shift-`");
    ide.input("side");
    ide.press("enter");
    assert_eq!(ide.git(&["branch", "--show-current"]), "side\n");
    for (branch, text) in [("side", "Side\n"), ("main", "Main\n")] {
        ide.git(&["switch", "--quiet", branch]);
        std::fs::write(&notes, text).unwrap();
        ide.git(&["commit", "--quiet", "--all", "--message", branch]);
    }

    ide.action(actions::MergeBranch);
    ide.press("enter");
    ide.press("cmd-enter");
    assert!(ide.has("Continue merge"));
    ide.action(actions::Abort);
    ide.answer("Abort");
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "Main\n");

    ide.action(actions::MergeBranch);
    ide.press("enter");
    std::fs::write(&notes, "Both\n").unwrap();
    ide.press("cmd-enter");
    let subjects = ide.git(&["log", "--format=%s", "--first-parent"]);
    assert_eq!(subjects, "Merge branch 'side'\nmain\nFirst\n");
}

#[gpui_kit::test]
fn git_discard(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Other\n").unwrap();
    std::fs::write(ide.root.join("new.txt"), "New\n").unwrap();
    ide.press("cmd-k");
    ide.click("Commit new.txt");
    ide.press("cmd-alt-z");
    ide.answer("Cancel");
    assert_eq!(
        ide.git(&["status", "--short"]),
        " M notes.txt\n?? new.txt\n"
    );
    ide.press("cmd-alt-z");
    ide.answer("Discard");
    assert_eq!(ide.git(&["status", "--short"]), "?? new.txt\n");
}

#[gpui_kit::test]
fn gutter_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("run.sh"), "#!/bin/sh\necho one\nexit 3").unwrap();
    ide.open("run.sh");
    ide.press("cmd-down");
    ide.press("backspace");
    ide.input("4");
    ide.run_line(0);
    assert_eq!(ide.program_output("Exit code 4"), "one\n");
    assert_eq!(ide.unsaved(), 0);

    ide.press("ctrl-r");
    assert_eq!(ide.program_output("Exit code 4"), "one\n");
}

#[gpui_kit::test]
fn stopped_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("Makefile"), "serve:\n\t@echo up; sleep 60\n").unwrap();
    ide.reactivate();
    ide.press("ctrl-alt-r");
    ide.input("serve");
    ide.press("enter");
    ide.program_output("Running");
    ide.press("cmd-f2");
    ide.program_output("Stopped");
}

#[gpui_kit::test]
fn chosen_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let makefile = "first:\n\t@echo one\nsecond:\n\t@echo two\n";
    std::fs::write(ide.root.join("Makefile"), makefile).unwrap();
    ide.reactivate();
    ide.click("first");
    ide.click("second");
    assert!(ide.has("second"));
    ide.click("Run");
    assert_eq!(ide.program_output("Finished"), "two\n");
    assert!(ide.has("second"));
}

#[gpui_kit::test]
fn unsaved_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let file = ide.root.join("run.sh");
    std::fs::write(&file, "#!/bin/sh\n").unwrap();
    ide.open("run.sh");
    ide.input("#");
    std::fs::write(&file, "theirs\n").unwrap();
    ide.press("cmd-z");
    ide.press("cmd-down");
    ide.input("true");
    ide.run_line(0);
    ide.answer("Cancel");
    let output = ide.output();
    assert_eq!(ide.cx.update(|cx| output.read(cx).status().to_owned()), "");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs\n");
}

const CODE: &str = "struct Tab;

fn open(tab: Tab) {
    close(tab);
}

fn close(tab: Tab) {}
";

#[gpui_kit::test]
fn declarations_and_usages(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    std::fs::write(ide.root.join("src/main.rs"), "fn main() { open(tab()) }\n").unwrap();
    ide.open("src/main.rs");
    let at = |path: &str, line| Some((path.to_string(), String::new(), line));

    ide.caret("open");
    ide.press("cmd-b");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
    // The declaration leads to its usages, and the choice between them is by keyboard.
    ide.press("cmd-b");
    assert!(ide.has("fn open(tab: Tab) {"));
    ide.input("main");
    ide.press("enter");
    assert_eq!(ide.current(), at("src/main.rs", 1));

    ide.press("cmd-[");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
    ide.press("cmd-[");
    assert_eq!(ide.current(), at("src/main.rs", 1));
    ide.press("cmd-]");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
}

#[gpui_kit::test]
fn name_click(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.follow("close(tab);");
    assert_eq!(ide.current(), Some(("src/tab.rs".into(), "".into(), 7)));
}

#[gpui_kit::test]
fn file_structure(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.press("cmd-f12");
    ide.input("close");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/tab.rs".into(), "".into(), 7)));
}

#[gpui_kit::test]
fn repeated_names(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.caret("tab: Tab) {\n");
    // The other function has a variable of its own with this name.
    assert_eq!(ide.repeated(), ["tab", "tab"]);
    ide.caret("Tab;");
    assert_eq!(ide.repeated(), ["Tab", "Tab", "Tab"]);
    ide.caret("struct");
    assert_eq!(ide.repeated(), [""; 0]);
}
