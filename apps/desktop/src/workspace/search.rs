use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::command::{Command, CommandState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, IndexPath, WindowExt, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use project::{FileMatches, LINE_LIMIT};

use super::{dialog, places};
use crate::editor::{Jump, Place};

// Every keystroke would otherwise read the whole folder.
const PAUSE: Duration = Duration::from_millis(120);

pub struct TextSearch {
    root: PathBuf,
    found: Vec<FileMatches>,
    state: Entity<CommandState>,
    running: Task<()>,
}

impl EventEmitter<Jump> for TextSearch {}

impl TextSearch {
    pub fn new(
        root: PathBuf,
        query: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.set_query(query.clone(), window, cx);
            state
        });
        let mut search = Self {
            root,
            found: Vec::new(),
            state,
            running: Task::ready(()),
        };
        search.run(&query, window, cx);
        search
    }

    fn run(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let searching = !query.is_empty();
        self.state
            .update(cx, |state, cx| state.set_loading(searching, window, cx));
        if !searching {
            self.running = Task::ready(());
            self.found.clear();
            return cx.notify();
        }
        let (root, query) = (self.root.clone(), query.to_string());
        self.running = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            // A new query drops this task and the token with it, which stops the old search.
            let token = Arc::new(());
            let alive = Arc::downgrade(&token);
            let found = cx
                .background_spawn(async move {
                    project::search(&root, &query, || alive.strong_count() > 0)
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                match found {
                    Ok(found) => this.found = found,
                    Err(error) => {
                        window.push_notification(Notification::error(error.to_string()), cx)
                    }
                }
                this.state
                    .update(cx, |state, cx| state.set_loading(false, window, cx));
                cx.notify();
            })
            .ok();
        });
    }
}

impl Focusable for TextSearch {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for TextSearch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let confirm = window.listener_for(&cx.entity(), |this, index: &IndexPath, _, cx| {
            // What is listed until then was found for the previous query.
            if this.state.read(cx).is_loading() {
                return;
            }
            if let Some((path, found)) = places::place(&this.root, &this.found, index) {
                let place = Some(Place::Bytes(found));
                cx.emit(Jump { path, place });
            }
        });
        let command = dialog::list(&self.state, window, cx)
            .placeholder("Search in folder")
            .empty(|state, _, cx| {
                let searched = !state.query(cx).is_empty();
                let note = searched.then_some("No results found.");
                div().py_6().text_center().text_sm().children(note)
            })
            .filterable(false)
            .on_query(cx.listener(|this, query: &str, window, cx| this.run(query, window, cx)))
            .on_confirm(move |index, window, cx| confirm(&index, window, cx));
        let groups = self.found.iter().map(places::group);
        let lines: usize = self.found.iter().map(|file| file.lines.len()).sum();
        v_flex()
            .child(groups.fold(command, Command::group))
            .when(lines == LINE_LIMIT, |view| {
                let note = format!("The first {LINE_LIMIT} lines");
                view.child(
                    div()
                        .px_3()
                        .py_2()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(note),
                )
            })
    }
}
