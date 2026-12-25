use git::Commit;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffFile, DiffHunkSeparator, DiffMode, DiffState,
};
use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::message::render_message;
use crate::actions::{NextChange, PreviousChange, ToggleSplit};

#[derive(Default)]
struct Layout(DiffMode);

impl Global for Layout {}

pub struct Patch {
    /// Without one, these are the changes since the last commit.
    commit: Option<Commit>,
    files: Entity<DiffState>,
}

impl Patch {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            commit: None,
            files: cx.new(|cx| DiffState::new([], cx)),
        }
    }

    pub fn commit(&self) -> Option<&Commit> {
        self.commit.as_ref()
    }

    pub fn files<'a>(&self, cx: &'a App) -> &'a [DiffFile] {
        self.files.read(cx).files()
    }

    pub fn show(&mut self, commit: Option<Commit>, files: Vec<DiffFile>, cx: &mut Context<Self>) {
        let mode = cx.default_global::<Layout>().0;
        if self.commit == commit {
            self.files.update(cx, |state, cx| {
                state.set_files(files, cx);
                state.set_mode(mode, cx);
            });
        } else {
            self.commit = commit;
            self.files = cx.new(|cx| DiffState::new(files, cx).with_mode(mode));
        }
        cx.notify();
    }

    pub fn scroll_to(&self, file: &str, cx: &mut App) {
        self.files
            .update(cx, |files, cx| files.scroll_to_file(file, cx));
    }

    pub fn next_change(&mut self, _: &NextChange, _: &mut Window, cx: &mut Context<Self>) {
        self.files.update(cx, DiffState::next_change);
    }

    pub fn previous_change(&mut self, _: &PreviousChange, _: &mut Window, cx: &mut Context<Self>) {
        self.files.update(cx, DiffState::previous_change);
    }

    pub fn toggle_split(&mut self, _: &ToggleSplit, _: &mut Window, cx: &mut Context<Self>) {
        let mode = match self.files.read(cx).mode() {
            DiffMode::Split => DiffMode::Unified,
            _ => DiffMode::Split,
        };
        cx.set_global(Layout(mode));
        self.files.update(cx, |files, cx| files.set_mode(mode, cx));
    }
}

impl Render for Patch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let commit = self.commit.as_ref();
        let diff = Diff::new(&self.files)
            .change_indicator(DiffChangeIndicator::Bars)
            .hunk_separator(DiffHunkSeparator::LineInfo)
            .border_0();
        v_flex()
            .size_full()
            .p_2()
            .children(commit.map(|commit| render_message(commit, self.files(cx), window, cx)))
            .child(div().flex_1().min_h_0().child(diff))
    }
}
