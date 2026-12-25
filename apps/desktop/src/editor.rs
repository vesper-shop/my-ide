mod indentation;
mod language;
mod names;
mod prose;
mod run_marks;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{
    self, EditorState, GutterColumn, GutterDecoration, GutterDecorationCollection, InputEvent,
    InputHitArea, LineDecorationCollection, Position, RangeDecoration, RangeDecorationCollection,
    RangeDecorationStyle, RopeExt as _,
};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, Rope, WindowExt};
use gpui_kit::*;
use runner::Target;

use self::names::NameLinks;
use self::prose::Prose;
use self::run_marks::RunMarks;
use crate::theme;

// Larger files are data rather than source, and are parsed again on every edit.
const SOURCE_SIZE: usize = 512 * 1024;
// The caret passes many names on its way.
const PAUSE: Duration = Duration::from_millis(100);

#[derive(Clone, PartialEq)]
pub struct Jump {
    pub path: PathBuf,
    pub place: Option<Place>,
}

#[derive(Clone, PartialEq)]
pub enum Place {
    Line(usize),
    Bytes(Range<usize>),
}

pub struct File {
    path: PathBuf,
    name: SharedString,
    text: String,
    committed: Option<Arc<str>>,
}

impl File {
    pub fn read(path: PathBuf) -> Result<Self, String> {
        let Some(name) = path.file_name() else {
            return Err("It is not a file.".into());
        };
        let name = name.to_string_lossy().into_owned().into();
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        match String::from_utf8(bytes) {
            Ok(text) => {
                let repository = git::Repository::containing(&path);
                let committed = repository.and_then(|repository| repository.committed(&path));
                Ok(Self {
                    path,
                    name,
                    text,
                    committed: committed.map(Arc::from),
                })
            }
            Err(_) => Err("It is not a UTF-8 text file.".into()),
        }
    }
}

pub struct Editor {
    path: PathBuf,
    name: SharedString,
    /// What Markdown shows until its source is asked for.
    prose: Option<Entity<Prose>>,
    is_source: bool,
    state: Entity<EditorState>,
    saved: Rope,
    is_dirty: bool,
    targets: Rc<[Target]>,
    marks: LineDecorationCollection,
    caret: usize,
    uses: RangeDecorationCollection,
    finding_uses: Task<()>,
    committed: Option<Arc<str>>,
    changes: GutterDecorationCollection,
    finding_changes: Task<()>,
}

pub struct Saved;

#[derive(Clone)]
pub struct Followed(pub Position);

impl EventEmitter<Target> for Editor {}
impl EventEmitter<Followed> for Editor {}
impl EventEmitter<Jump> for Editor {}
impl EventEmitter<Saved> for Editor {}

impl Editor {
    pub fn new(file: File, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let File {
            path,
            name,
            text,
            committed,
        } = file;
        let language = Language::from_str(&language::of(&name));
        let is_markdown = language == Language::Markdown;
        let prose = is_markdown.then(|| cx.new(|cx| Prose::new(&path, &text, cx)));
        if let Some(prose) = &prose {
            cx.subscribe(prose, |_, _, jump: &Jump, cx| cx.emit(jump.clone()))
                .detach();
        }
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .soft_wrap(is_markdown || language == Language::Plain)
                .folding(!is_markdown)
                .tab_size(indentation::of(&text))
                .gutter_order([GutterColumn::FoldIcons, GutterColumn::Icons])
                .language(language.name())
                .default_value(text)
        });
        cx.subscribe(&state, |this, state, event, cx| {
            if let InputEvent::Change = event {
                this.is_dirty = *state.read(cx).text() != this.saved;
                this.find_targets(cx);
                this.find_uses(cx);
                this.find_changes(cx);
                this.update_prose(cx);
                cx.notify();
            }
        })
        .detach();
        cx.observe(&state, |this, state, cx| {
            let caret = state.read(cx).selected_range().end;
            if this.caret != caret {
                this.caret = caret;
                this.find_uses(cx);
            }
            // The tabs show the caret's position.
            cx.notify();
        })
        .detach();
        let targets = Rc::from([]);
        let this = cx.weak_entity();
        let (marks, uses, changes) = state.update(cx, |state, cx| {
            let lsp = state.lsp_mut();
            lsp.definition_provider = Some(Rc::new(NameLinks(path.clone())));
            lsp.show_document = Some(Rc::new(move |link, _, cx| {
                let Some(name) = link.selection else {
                    return false;
                };
                this.update(cx, |_, cx| cx.emit(Followed(name.start)))
                    .is_ok()
            }));
            let marks = RunMarks(Rc::clone(&targets));
            let marks = state.create_line_decorations_collection(Rc::new(marks), cx);
            (
                marks,
                state.create_range_decorations_collection(Vec::new(), cx),
                state.create_gutter_decorations_collection(Vec::new(), cx),
            )
        });
        let mut editor = Self {
            path,
            name,
            is_source: prose.is_none(),
            prose,
            saved: state.read(cx).text().clone(),
            state,
            is_dirty: false,
            targets,
            marks,
            caret: 0,
            uses,
            finding_uses: Task::ready(()),
            committed,
            changes,
            finding_changes: Task::ready(()),
        };
        editor.find_targets(cx);
        editor.find_changes(cx);
        editor
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> SharedString {
        self.name.clone()
    }

    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    pub fn is_markdown(&self) -> bool {
        self.prose.is_some()
    }

    pub fn is_source(&self) -> bool {
        self.is_source
    }

    pub fn toggle_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prose.is_some() {
            self.is_source = !self.is_source;
            self.update_prose(cx);
            window.focus(&self.focus_handle(cx), cx);
            cx.notify();
        }
    }

    fn update_prose(&self, cx: &mut Context<Self>) {
        if let Some(prose) = &self.prose
            && !self.is_source
        {
            let text = self.state.read(cx).text().to_string();
            prose.update(cx, |prose, cx| prose.set_text(&text, cx));
        }
    }

    pub fn select(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.is_source = true;
        let is_visible = self.state.update(cx, |state, cx| {
            let rows = state.visible_row_range();
            match place {
                Place::Line(line) => {
                    let row = line.saturating_sub(1) as u32;
                    state.set_cursor_position(Position::new(row, 0), window, cx)
                }
                Place::Bytes(range) => state.set_selected_range(range, cx),
            }
            let row = state.cursor_position().line as usize;
            rows.is_some_and(|rows| rows.contains(&row))
        });
        if !is_visible {
            // Where the line is on the screen is known once a frame has shown it.
            cx.on_next_frame(window, |_, window, cx| {
                cx.on_next_frame(window, |this, _, cx| this.center_caret(cx));
            });
        }
    }

    fn center_caret(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            let row = state.cursor_position().line as usize;
            if let Some(line) = state.row_bounds(row) {
                let distance = state.input_bounds().center().y - line.center().y;
                state.scroll_by_y_f64(distance.into(), cx);
            }
        });
    }

    fn find_uses(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text().clone();
        if text.len() > SOURCE_SIZE {
            return;
        }
        let (path, caret) = (self.path.clone(), self.caret);
        self.finding_uses = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let uses = cx.background_spawn(async move { names::repeated(&path, &text, caret) });
            let uses = uses.await;
            this.update(cx, |this, cx| {
                // Setting them draws the window.
                if uses.is_empty() && this.uses.get_ranges(cx).is_empty() {
                    return;
                }
                let color = cx.theme().selection;
                let uses = uses.into_iter().map(|range| {
                    RangeDecoration::new(range)
                        .with_style(RangeDecorationStyle::Fill)
                        .with_color(color)
                });
                this.uses.set(uses.collect(), cx);
            })
            .ok();
        });
    }

    fn find_changes(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text().clone();
        let Some(committed) = self.committed.clone() else {
            return self.changes.clear(cx);
        };
        if text.len() > SOURCE_SIZE {
            return;
        }
        self.finding_changes = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let changes = cx.background_spawn(async move {
                let changes = git::line_changes(&committed, &text.to_string()).into_iter();
                let changes = changes.map(|change| {
                    let start = text.line_start_offset(change.lines.start);
                    let end = text.line_start_offset(change.lines.end);
                    (change.kind, start..end)
                });
                changes.collect::<Vec<_>>()
            });
            let changes = changes.await;
            this.update(cx, |this, cx| {
                let marks = changes.into_iter().map(|(kind, range)| {
                    GutterDecoration::new(range).with_color(theme::change_color(kind, cx))
                });
                let marks = marks.collect();
                this.changes.set(marks, cx);
            })
            .ok();
        });
    }

    fn find_targets(&mut self, cx: &mut App) {
        let text = self.state.read(cx).text();
        self.targets = if text.len() <= SOURCE_SIZE {
            runner::targets(&self.path, &text.to_string()).into()
        } else {
            Rc::from([])
        };
        let marks = RunMarks(Rc::clone(&self.targets));
        self.marks.set_provider(Rc::new(marks), cx);
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    fn target_at(&self, position: Point<Pixels>, cx: &App) -> Option<&Target> {
        let hit = self.state.read(cx).hit_test(position)?;
        let on_icon = matches!(
            hit.area,
            InputHitArea::Gutter {
                column: Some(GutterColumn::Icons),
                ..
            }
        );
        let mut targets = self.targets.iter();
        targets.find(|target| on_icon && !hit.spacer && Some(target.line) == hit.row)
    }

    pub fn reload(&self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let file = cx.background_spawn(async move { File::read(path) });
        cx.spawn_in(window, async move |this, cx| {
            // A file that is gone or no longer text keeps showing what was last read.
            let Ok(File {
                text, committed, ..
            }) = file.await
            else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                if this.committed != committed {
                    this.committed = committed;
                    this.find_changes(cx);
                }
                if this.is_dirty || this.saved == *text {
                    return;
                }
                this.state.update(cx, |state, cx| {
                    let (selection, scroll) = (state.selected_range(), state.scroll_offset());
                    state.replace_all(text, window, cx);
                    state.set_selected_range(selection, cx);
                    state.set_scroll_offset(scroll, cx);
                    this.saved = state.text().clone();
                });
            })
            .ok();
        })
        .detach();
    }

    /// Resolves to whether the file was written.
    pub fn save(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let is_saved =
            |bytes: Vec<u8>| std::str::from_utf8(&bytes).is_ok_and(|text| self.saved == *text);
        let conflict = std::fs::read(&self.path).is_ok_and(|bytes| !is_saved(bytes));
        let answer = conflict.then(|| {
            window.prompt(
                PromptLevel::Warning,
                &format!("“{}” changed on disk.", self.name),
                Some("Saving replaces those changes with yours."),
                &["Overwrite", "Cancel"],
                cx,
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Some(answer) = answer
                && answer.await != Ok(0)
            {
                return false;
            }
            this.update_in(cx, |this, window, cx| {
                let text = this.state.read(cx).text().clone();
                if let Err(error) = std::fs::write(&this.path, text.to_string()) {
                    let error = Notification::error(error.to_string());
                    window.push_notification(error.title("Could not save the file"), cx);
                    return false;
                }
                this.saved = text;
                this.is_dirty = false;
                cx.emit(Saved);
                cx.notify();
                true
            })
            .unwrap_or(false)
        })
    }
}

impl Focusable for Editor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.prose {
            Some(prose) if !self.is_source => prose.focus_handle(cx),
            _ => self.state.focus_handle(cx),
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().size_full().pt_2();
        if let Some(prose) = &self.prose
            && !self.is_source
        {
            return page.child(prose.clone());
        }
        let run = cx.listener(|this, event: &MouseDownEvent, _, cx| {
            if event.button == MouseButton::Left
                && let Some(target) = this.target_at(event.position, cx)
            {
                cx.stop_propagation();
                cx.emit(target.clone());
            }
        });
        let editor = input::Editor::new(&self.state)
            .appearance(false)
            .bordered(false)
            .h(relative(1.0));
        // The gutter paints its own background, which would square the card's corner.
        page.pl(cx.theme().radius_lg)
            .capture_any_mouse_down(run)
            .child(editor)
    }
}

#[cfg(test)]
impl Editor {
    pub fn changed_lines(&self, cx: &App) -> Vec<Range<usize>> {
        self.changes.get_ranges(cx)
    }

    pub fn marked_uses(&self, cx: &App) -> Vec<Range<usize>> {
        self.uses.get_ranges(cx)
    }
}
