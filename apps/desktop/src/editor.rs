mod anchors;
mod document;
mod file;
mod indentation;
mod language;
mod marks;
mod names;
mod picture;
mod prose;
mod run_marks;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{
    self, EditorState, GutterColumn, GutterDecorationCollection, InputEvent,
    LineDecorationCollection, Position, RangeDecorationCollection, RopeExt as _,
};
use gpui_kit::component::{ActiveTheme, Rope};
use gpui_kit::*;
use runner::Target;

pub use self::document::Document;
pub use self::file::Content;
use self::names::NameLinks;
pub use self::picture::Picture;
use self::prose::Prose;
use self::run_marks::RunMarks;

// Larger files are data rather than source, and are parsed again on every edit.
const SOURCE_SIZE: usize = 512 * 1024;
#[derive(Clone, PartialEq)]
pub struct Jump {
    pub path: PathBuf,
    pub place: Option<Place>,
}

#[derive(Clone, PartialEq)]
pub enum Place {
    Line(usize),
    Bytes(Range<usize>),
    Heading(String),
    /// An offset in the source, to show in rendered Markdown.
    Read(usize),
}

pub struct Editor {
    path: PathBuf,
    name: SharedString,
    /// What is shown until the source is asked for.
    preview: Option<Preview>,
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
    is_committed_outdated: bool,
    reading_committed: Task<()>,
    changes: GutterDecorationCollection,
    finding_changes: Task<()>,
}

enum Preview {
    Prose(Entity<Prose>),
    Picture(Entity<Picture>),
}

pub struct Saved;

#[derive(Clone)]
pub struct Followed(pub Position);

impl EventEmitter<Target> for Editor {}
impl EventEmitter<Followed> for Editor {}
impl EventEmitter<Jump> for Editor {}
impl EventEmitter<Saved> for Editor {}

impl Editor {
    pub fn new(path: PathBuf, text: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = SharedString::new(name);
        let language = Language::from_str(&language::of(&name));
        let is_markdown = language == Language::Markdown;
        let preview = if is_markdown {
            let prose = cx.new(|cx| Prose::new(&path, text.clone(), cx));
            cx.subscribe(&prose, |_, _, jump: &Jump, cx| cx.emit(jump.clone()))
                .detach();
            Some(Preview::Prose(prose))
        } else if name.to_lowercase().ends_with(".svg") {
            let picture = cx.new(|cx| Picture::new(drawing(&text), cx));
            // The tabs show its size.
            cx.observe(&picture, |_, _, cx| cx.notify()).detach();
            Some(Preview::Picture(picture))
        } else {
            None
        };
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
                this.update_preview(cx);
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
            is_source: preview.is_none(),
            preview,
            saved: state.read(cx).text().clone(),
            state,
            is_dirty: false,
            targets,
            marks,
            caret: 0,
            uses,
            finding_uses: Task::ready(()),
            committed: None,
            is_committed_outdated: true,
            reading_committed: Task::ready(()),
            changes,
            finding_changes: Task::ready(()),
        };
        editor.find_targets(cx);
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

    pub fn has_preview(&self) -> bool {
        self.preview.is_some()
    }

    fn shown_preview(&self) -> Option<&Preview> {
        self.preview.as_ref().filter(|_| !self.is_source)
    }

    pub fn picture(&self) -> Option<&Entity<Picture>> {
        match &self.preview {
            Some(Preview::Picture(picture)) => Some(picture),
            _ => None,
        }
    }

    pub fn is_source(&self) -> bool {
        self.is_source
    }

    pub fn place(&self, cx: &App) -> Option<Place> {
        match self.shown_preview() {
            Some(Preview::Prose(prose)) => prose.read(cx).top(cx).map(Place::Read),
            Some(Preview::Picture(_)) => None,
            None => Some(Place::Bytes(self.caret..self.caret)),
        }
    }

    pub fn toggle_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prose = match &self.preview {
            Some(Preview::Prose(prose)) => prose,
            Some(Preview::Picture(_)) => {
                self.is_source = !self.is_source;
                self.update_preview(cx);
                window.focus(&self.focus_handle(cx), cx);
                return cx.notify();
            }
            None => return,
        };
        if self.is_source {
            let state = self.state.read(cx);
            let caret = state.cursor_position().line as usize;
            let hidden = state
                .visible_row_range()
                .filter(|rows| !rows.contains(&caret));
            let top = hidden.map(|rows| state.text().line_start_offset(rows.start));
            self.read(Place::Read(top.unwrap_or(self.caret)), cx);
        } else {
            let prose = prose.read(cx);
            match prose.top(cx) {
                Some(top) if prose.position(self.caret, cx).is_none() => {
                    self.select(Place::Bytes(top..top), window, cx)
                }
                _ => self.is_source = true,
            }
        }
        window.focus(&self.focus_handle(cx), cx);
        cx.notify();
    }

    fn read(&mut self, place: Place, cx: &mut Context<Self>) {
        let Some(Preview::Prose(prose)) = &self.preview else {
            return;
        };
        self.is_source = false;
        prose.update(cx, |prose, cx| prose.show(place, cx));
        self.update_preview(cx);
    }

    fn update_preview(&self, cx: &mut Context<Self>) {
        let Some(preview) = self.shown_preview() else {
            return;
        };
        let text = self.state.read(cx).text().to_string();
        match preview {
            Preview::Prose(prose) => prose.update(cx, |prose, cx| prose.set_source(text, cx)),
            Preview::Picture(picture) => {
                picture.update(cx, |picture, cx| picture.set_source(drawing(&text), cx))
            }
        }
    }

    pub fn select(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let range = match place {
            Place::Line(line) => {
                let start = self.state.read(cx).text();
                let start = start.line_start_offset(line.saturating_sub(1));
                start..start
            }
            Place::Bytes(range) => range,
            Place::Heading(_) | Place::Read(_) => return self.read(place, cx),
        };
        self.is_source = true;
        let is_visible = self.state.update(cx, |state, cx| {
            let rows = state.visible_row_range();
            state.set_selected_range(range, cx);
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

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }
}

fn drawing(text: &str) -> Image {
    Image::from_bytes(ImageFormat::Svg, text.into())
}

impl Focusable for Editor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.shown_preview() {
            Some(Preview::Prose(prose)) => prose.focus_handle(cx),
            Some(Preview::Picture(picture)) => picture.focus_handle(cx),
            None => self.state.focus_handle(cx),
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().size_full().pt_2();
        match self.shown_preview() {
            Some(Preview::Prose(prose)) => return page.child(prose.clone()),
            Some(Preview::Picture(picture)) => return page.child(picture.clone()),
            None => {}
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
    pub fn rendered_position(&self, text: &str, cx: &App) -> Option<Point<Pixels>> {
        let offset = self.state.read(cx).value().find(text)?;
        let Some(Preview::Prose(prose)) = &self.preview else {
            return None;
        };
        prose.read(cx).position(offset, cx)
    }

    pub fn changed_lines(&self, cx: &App) -> Vec<Range<usize>> {
        self.changes.get_ranges(cx)
    }

    pub fn marked_uses(&self, cx: &App) -> Vec<Range<usize>> {
        self.uses.get_ranges(cx)
    }
}
