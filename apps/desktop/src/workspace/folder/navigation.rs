use std::sync::Arc;

use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use project::FileMatches;
use symbols::{Found, Reference, Running, Source};

use super::Folder;
use crate::actions::{FileStructure, FindUsages, SearchFolder};
use crate::editor::{Jump, Place};
use crate::workspace::finder::{FileFinder, TextQuery};
use crate::workspace::places::Places;
use crate::workspace::search::TextSearch;
use crate::workspace::show_dialog;

impl Folder {
    pub(super) fn find_file(&self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.tabs.read(cx).current(cx);
        let current = current.and_then(|editor| editor.path().strip_prefix(&self.root).ok());
        let current = current.map(|path| path.to_string_lossy().into_owned());
        let root = self.root.clone();
        let finder = cx.new(|cx| FileFinder::new(root, current, query, window, cx));
        cx.subscribe_in(&finder, window, |this, _, TextQuery(text), window, cx| {
            window.close_all_dialogs(cx);
            this.search_text(text.clone(), window, cx);
        })
        .detach();
        self.show_jumps(finder, window, cx);
    }

    pub(super) fn find_text(
        &mut self,
        _: &SearchFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self.tabs.read(cx).current(cx);
        let selected = selected.map(|editor| editor.state().read(cx).selected_value());
        // The search goes line by line.
        let query = selected.filter(|text| !text.contains('\n'));
        self.search_text(query.unwrap_or_default(), window, cx);
    }

    fn search_text(&self, query: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let search = cx.new(|cx| TextSearch::new(root, query, window, cx));
        self.show_jumps(search, window, cx);
    }

    pub(super) fn find_usages(
        &mut self,
        _: &FindUsages,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(editor) = self.tabs.read(cx).current(cx) {
            let caret = editor.state().read(cx).selected_range().end;
            self.look_up(caret, Reference::uses, window, cx);
        }
    }

    pub(super) fn look_up(
        &mut self,
        offset: usize,
        find: fn(&Reference, Running) -> Option<Found>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.tabs.read(cx).current(cx) else {
            return;
        };
        let path = editor.path();
        let reference = Reference {
            root: self.root.clone(),
            file: path.strip_prefix(&self.root).unwrap_or(path).into(),
            text: editor.state().read(cx).text().to_string(),
            offset,
        };
        self.lookup = cx.spawn_in(window, async move |this, cx| {
            // A new lookup drops this task and the token with it, which stops the old one.
            let token = Arc::new(());
            let alive = Arc::downgrade(&token);
            let found = cx
                .background_spawn(async move { find(&reference, &|| alive.strong_count() > 0) })
                .await;
            if let Some(found) = found {
                this.update_in(cx, |this, window, cx| this.show_found(found, window, cx))
                    .ok();
            }
        });
    }

    fn show_found(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let Found { name, places } = found;
        let (title, files) = match places {
            symbols::Places::Declarations(files) => {
                match files.iter().map(|file| file.lines.len()).sum() {
                    0 => {
                        let note = format!("“{name}” is not declared in this folder.");
                        return window.push_notification(Notification::new().message(note), cx);
                    }
                    1 => {
                        let (file, line) = (&files[0], &files[0].lines[0]);
                        let jump = Jump {
                            path: self.root.join(&file.path),
                            place: Some(Place::Bytes(line.range.start..line.range.start)),
                        };
                        return self.tabs.update(cx, |tabs, cx| tabs.open(jump, window, cx));
                    }
                    _ => (format!("Declarations of {name}"), files),
                }
            }
            symbols::Places::Uses(files) => (format!("Usages of {name}"), files),
        };
        self.show_places(title, files, window, cx);
    }

    pub(super) fn show_structure(
        &mut self,
        _: &FileStructure,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.tabs.read(cx).current(cx) else {
            return;
        };
        let path = editor.path();
        let text = editor.state().read(cx).text().to_string();
        let Some(source) = Source::parse(path, &text) else {
            return;
        };
        let file = path.strip_prefix(&self.root).unwrap_or(path);
        let file = FileMatches {
            path: file.to_string_lossy().into_owned(),
            lines: project::lines(&text, source.declarations().iter().cloned()),
        };
        self.show_places("File structure".into(), vec![file], window, cx);
    }

    fn show_places(
        &mut self,
        title: String,
        files: Vec<FileMatches>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let places = cx.new(|cx| Places::new(title, root, files, window, cx));
        self.show_jumps(places, window, cx);
    }

    fn show_jumps<V: Render + Focusable + EventEmitter<Jump>>(
        &self,
        list: Entity<V>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.tabs
            .update(cx, |tabs, cx| tabs.follow(&list, window, cx));
        show_dialog(list, window, cx);
    }
}
