use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::command::{CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::*;

use super::dialog;
use super::file_icon::file_icon;
use crate::editor::{Jump, Place};

const LIMIT: usize = 100;

pub struct FileFinder {
    root: PathBuf,
    /// The file in front, which a query of only `:line` is about.
    current: Option<String>,
    files: Vec<String>,
    shown: Vec<String>,
    line: Option<usize>,
    state: Entity<CommandState>,
}

pub struct TextQuery(pub SharedString);

impl EventEmitter<Jump> for FileFinder {}
impl EventEmitter<TextQuery> for FileFinder {}

impl FileFinder {
    pub fn new(
        root: PathBuf,
        current: Option<String>,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.set_query(query.to_string(), window, cx);
            state.set_loading(true, window, cx);
            state
        });
        let files = cx.background_spawn({
            let root = root.clone();
            async move { project::files(&root) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let files = files.await;
            this.update_in(cx, |this, window, cx| {
                this.files = files;
                let query = this.state.read(cx).query(cx);
                this.find(&query, cx);
                this.state
                    .update(cx, |state, cx| state.set_loading(false, window, cx));
            })
            .ok();
        })
        .detach();
        let mut finder = Self {
            root,
            current,
            files: Vec::new(),
            shown: Vec::new(),
            line: None,
            state,
        };
        finder.find(query, cx);
        finder
    }

    fn find(&mut self, query: &str, cx: &mut Context<Self>) {
        let (name, line) = match query.rsplit_once(':') {
            Some((name, line)) => (name, line.parse().ok()),
            None => (query, None),
        };
        self.line = line;
        self.shown = if query.starts_with(':') {
            self.current.iter().cloned().collect()
        } else {
            project::matching(&self.files, name, LIMIT)
        };
        cx.notify();
    }
}

impl Focusable for FileFinder {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for FileFinder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.shown.iter().map(|path| {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            let (folder, name) = (SharedString::new(folder), SharedString::new(name));
            CommandItem::new().label(path.clone()).child(move |_, cx| {
                let icon = Icon::new(file_icon(&name)).size_4();
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(icon.text_color(cx.theme().muted_foreground))
                    .child(dialog::row(name.clone(), folder.clone(), cx).min_w_0())
            })
        });
        let query = self.state.read(cx).query(cx);
        // While the files are read, Enter would take it for the best match.
        let is_offered = !self.state.read(cx).is_loading();
        let search = (is_offered && !query.is_empty() && !query.starts_with(':')).then(|| {
            let label = format!("Search “{query}” in the text of files");
            CommandItem::new().icon(IconName::Search).label(label)
        });
        let confirm = window.listener_for(&cx.entity(), |this, row: &usize, _, cx| {
            let Some(path) = this.shown.get(*row) else {
                return cx.emit(TextQuery(this.state.read(cx).query(cx)));
            };
            let path = this.root.join(path);
            let place = this.line.map(Place::Line);
            cx.emit(Jump { path, place });
        });
        dialog::list(&self.state, window, cx)
            .placeholder("Go to file, or :line")
            .filterable(false)
            .items(items.chain(search))
            .on_query(cx.listener(|this, query: &str, _, cx| this.find(query, cx)))
            .on_confirm(move |index, window, cx| confirm(&index.row, window, cx))
    }
}
