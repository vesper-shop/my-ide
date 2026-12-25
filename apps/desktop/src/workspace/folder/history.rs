use std::path::PathBuf;

use gpui_kit::*;

use super::{Folder, Page};
use crate::actions::{ShowFileHistory, ShowHistory};
use crate::workspace::git::History;

impl Folder {
    pub(super) fn show_history(
        &mut self,
        _: &ShowHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_history(None, window, cx);
    }

    pub(super) fn show_file_history(
        &mut self,
        _: &ShowFileHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.tabs.read(cx).path(cx) {
            self.toggle_history(Some(path.into()), window, cx);
        }
    }

    fn toggle_history(
        &mut self,
        file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Page::History(history) = &self.page
            && history.read(cx).file() == file.as_deref()
        {
            return self.show_page(Page::Files, window, cx);
        }
        let Some(changes) = self.repository_changes(window, cx) else {
            return;
        };
        let repository = changes.read(cx).repository().clone();
        let current = self.tabs.read(cx).path(cx);
        let current = current.map(PathBuf::from);
        let history = cx.new(|cx| History::new(repository, file, current.as_deref(), window, cx));
        self.tabs
            .update(cx, |tabs, cx| tabs.follow(&history, window, cx));
        self.sidebar_shown = true;
        self.show_page(Page::History(history), window, cx);
    }
}
