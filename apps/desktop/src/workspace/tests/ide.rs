use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{GutterColumn, InputHitArea};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::*;
use tempfile::TempDir;

use crate::workspace::output::Output;
use crate::workspace::tabs::Tabs;
use crate::workspace::{Folder, Recent, Workspace};
use crate::{actions, theme, windows};

pub const START: &str = if cfg!(target_os = "macos") {
    "cmd-up"
} else {
    "ctrl-home"
};
pub const END: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

pub struct Ide<'a> {
    _dir: TempDir,
    pub root: PathBuf,
    pub window: AnyWindowHandle,
    pub workspace: Entity<Workspace>,
    pub cx: &'a mut TestAppContext,
}

impl<'a> Ide<'a> {
    pub fn new(cx: &'a mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        // Paths are resolved when opened, and macOS keeps temporary files behind a link.
        let root = dunce::canonicalize(dir.path()).unwrap().join("project");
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

    pub fn open(&mut self, path: &str) {
        let paths = vec![self.root.join(path)];
        self.cx.update(|cx| windows::open(paths, cx)).detach();
        self.settle();
    }

    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.cx.executor().advance_clock(Duration::from_millis(200));
            self.cx.run_until_parked();
            self.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.render_frame(cx)
            });
        }
    }

    pub fn update<R>(&mut self, update: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| update(window, cx))
            .unwrap()
    }

    pub fn press(&mut self, key: &str) {
        self.update(|window, cx| window.press(key, cx));
        self.settle();
    }

    pub fn input(&mut self, text: &str) {
        self.update(|window, cx| window.input(text, cx));
        self.settle();
    }

    pub fn click(&mut self, label: &str) {
        self.update(|window, cx| {
            let center = window.find_by_label(label).bounds().center();
            window.drag(center, center, cx);
        });
        self.settle();
    }

    pub fn right_click(&mut self, label: &str) {
        self.update(|window, cx| {
            let position = window.find_by_label(label).bounds().center();
            let pressed = MouseDownEvent {
                button: MouseButton::Right,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(PlatformInput::MouseDown(pressed), cx)
        });
        self.settle();
    }

    pub fn reactivate(&mut self) {
        let other = self.cx.update(windows::create);
        let (other, _) = self.cx.foreground_executor().block_test(other).unwrap();
        self.cx
            .update_window(other, |_, window, _| window.activate_window())
            .unwrap();
        self.settle();
        self.update(|window, _| window.activate_window());
        self.settle();
    }

    pub fn init_repository(&mut self) {
        self.git(&["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "Someone"),
            ("user.email", "someone@example.com"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            self.git(&["config", key, value]);
        }
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--message=First"]);
        self.reactivate();
    }

    pub fn action(&mut self, action: impl Action) {
        self.update(|window, cx| window.dispatch_action(Box::new(action), cx));
        self.settle();
    }

    pub fn git(&self, arguments: &[&str]) -> String {
        let mut command = std::process::Command::new("git");
        let output = command.args(arguments).current_dir(&self.root).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn answer(&mut self, answer: &str) {
        assert!(self.cx.has_pending_prompt());
        self.cx.simulate_prompt_answer(answer);
        self.settle();
    }

    pub fn folder(&mut self) -> Option<Entity<Folder>> {
        let workspace = self.workspace.clone();
        self.cx
            .update(|cx| workspace.read(cx).folders.last().cloned())
    }

    pub fn shown_root(&mut self) -> PathBuf {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| folder.read(cx).root().to_owned())
    }

    pub fn tabs(&mut self) -> Option<Entity<Tabs>> {
        let folder = self.folder()?;
        Some(self.cx.update(|cx| folder.read(cx).tabs.clone()))
    }

    pub fn output(&mut self) -> Entity<Output> {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| folder.read(cx).output.clone())
    }

    pub fn has(&mut self, label: &str) -> bool {
        self.update(|window, _| !window.find_all_by_label(label).is_empty())
    }

    pub fn caret(&mut self, text: &str) {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let state = tabs.read(cx).editor(cx).unwrap().state().clone();
            state.update(cx, |state, cx| {
                let offset = state.value().find(text).unwrap();
                state.set_selected_range(offset..offset, cx);
            });
        });
        self.settle();
    }

    pub fn point_at(&mut self, text: &str) -> Point<Pixels> {
        let tabs = self.tabs().unwrap();
        self.update(|window, cx| {
            let state = tabs.read(cx).editor(cx).unwrap().state().read(cx);
            let start = state.value().find(text).unwrap();
            let bounds = state.range_to_bounds(&(start..start + 1)).unwrap();
            let moved = MouseMoveEvent {
                position: bounds.center(),
                pressed_button: None,
                modifiers: Modifiers::secondary_key(cx),
            };
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            bounds.center()
        })
    }

    pub fn follow(&mut self, text: &str) {
        self.update(|window, _| window.activate_window());
        self.settle();
        let position = self.point_at(text);
        self.settle();
        self.update(|window, cx| {
            let pressed = MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::secondary_key(cx),
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(PlatformInput::MouseDown(pressed), cx)
        });
        self.settle();
    }

    pub fn repeated(&mut self) -> Vec<String> {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let editor = tabs.read(cx).editor(cx).unwrap();
            let text = editor.state().read(cx).value();
            let marked = editor.marked_uses(cx).into_iter();
            marked.map(|range| text[range].to_string()).collect()
        })
    }

    pub fn changed(&mut self) -> Vec<String> {
        let tabs = self.tabs().unwrap();
        self.update(|_, cx| {
            let editor = tabs.read(cx).editor(cx).unwrap();
            let text = editor.state().read(cx).value();
            let changed = editor.changed_lines(cx).into_iter();
            changed.map(|range| text[range].to_string()).collect()
        })
    }

    pub fn open_prose(&mut self) {
        let parts = (1..=40).map(|part| format!("## Part {part}\n\nText {part}\n\n"));
        let parts: String = parts.collect();
        let links = "[thirty](#part-30) [same](#part-1-1) [guide](src/guide.md#usage)";
        let text = format!("{links}\n\n{parts}## Part 1\n\nLast\n");
        std::fs::write(self.root.join("long.md"), text).unwrap();
        self.open("long.md");
    }

    pub fn rendered(&mut self, text: &str) -> Option<Point<Pixels>> {
        let tabs = self.tabs().unwrap();
        self.cx.update(|cx| {
            let editor = tabs.read(cx).editor(cx).unwrap();
            editor.rendered_position(text, cx)
        })
    }

    pub fn click_rendered(&mut self, text: &str) {
        let position = self.rendered(text).unwrap();
        self.update(|window, cx| window.drag(position, position, cx));
        self.settle();
    }

    pub fn scroll_at(&mut self, position: Point<Pixels>, lines: f32) {
        let event = ScrollEvent {
            position,
            delta: ScrollDelta::Lines(point(0.0, lines)),
            ..Default::default()
        };
        self.update(|window, cx| window.dispatch_event(PlatformInput::Scroll(event), cx));
        self.settle();
    }

    pub fn compared(&mut self) -> Vec<String> {
        let folder = self.folder().unwrap();
        self.cx.update(|cx| {
            let patch = folder.read(cx).patch(cx).unwrap().read(cx);
            let files = patch.files(cx).iter();
            files.map(|file| file.path().to_string()).collect()
        })
    }

    pub fn run_line(&mut self, line: usize) {
        let tabs = self.tabs().unwrap();
        self.update(|window, cx| {
            let state = tabs.read(cx).editor(cx).unwrap().state().read(cx);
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
    pub fn program_output(&mut self, expected: &str) -> String {
        self.wait_for_output(|status, _| status.contains(expected))
    }

    pub fn wait_for_output(&mut self, is_expected: impl Fn(&str, &str) -> bool) -> String {
        let output = self.output();
        let started = Instant::now();
        loop {
            let (status, text) = self.cx.update(|cx| {
                let output = output.read(cx);
                (output.status().to_string(), output.text(cx))
            });
            if is_expected(&status, &text) {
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

    pub fn visible_output(&mut self) -> Vec<String> {
        let output = self.output();
        self.cx.update(|cx| output.read(cx).visible_lines(cx))
    }

    pub fn scroll(&mut self, label: &str, lines: f32) {
        let position = self.update(|window, _| window.find_by_label(label).bounds().center());
        self.scroll_at(position, lines);
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        let size = size(px(width), px(height));
        self.cx.simulate_window_resize(self.window, size);
        self.settle();
    }

    pub fn is_inside(&mut self, label: &str) -> bool {
        self.update(|window, _| {
            let bounds = window.find_by_label(label).bounds();
            bounds.top() >= px(0.0) && bounds.bottom() <= window.viewport_size().height
        })
    }

    pub fn current(&mut self) -> Option<(String, String, u32)> {
        let (root, tabs) = (self.root.clone(), self.tabs()?);
        self.cx.update(|cx| {
            let editor = tabs.read(cx).editor(cx)?;
            let path = editor.path().strip_prefix(&root).unwrap();
            let state = editor.state().read(cx);
            Some((
                path.display().to_string().replace('\\', "/"),
                state.selected_value().to_string(),
                state.cursor_position().line + 1,
            ))
        })
    }

    pub fn text(&mut self) -> String {
        let tabs = self.tabs().unwrap();
        self.cx.update(|cx| {
            let editor = tabs.read(cx).editor(cx).unwrap();
            editor.state().read(cx).text().to_string()
        })
    }

    pub fn note(&mut self) -> Option<String> {
        let tabs = self.tabs()?;
        self.cx.update(|cx| tabs.read(cx).current()?.note(cx))
    }

    pub fn unsaved(&mut self) -> usize {
        let workspace = self.workspace.clone();
        self.cx.update(|cx| workspace.read(cx).unsaved(cx))
    }
}
