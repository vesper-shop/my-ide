use git::Commit;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffFile, DiffHunkSeparator, DiffMode, DiffState,
};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use crate::actions::{NextChange, PreviousChange, ToggleSplit};

/// The way every patch is shown, also the next one to open.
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

fn render_commit(commit: &Commit, cx: &App) -> Div {
    let Commit {
        id,
        subject,
        body,
        refs,
        author,
        age,
    } = commit;
    let muted = cx.theme().muted_foreground;
    let header = h_flex()
        .h(px(44.0))
        .gap_3()
        .text_sm()
        .child(div().truncate().child(subject.clone()))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(muted)
                .child(format!("{author}, {age}  {}  {refs}", &id[..8])),
        );
    let body = (!body.is_empty()).then(|| {
        div()
            .id("body")
            .max_h(px(160.0))
            .overflow_y_scroll()
            .pb_4()
            .text_sm()
            .text_color(muted)
            .child(body.clone())
    });
    v_flex()
        .flex_none()
        .px(px(20.0))
        .child(header)
        .children(body)
}

impl Render for Patch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let commit = self.commit.as_ref();
        let diff = Diff::new(&self.files)
            .change_indicator(DiffChangeIndicator::Bars)
            .hunk_separator(DiffHunkSeparator::LineInfo)
            .border_0();
        v_flex()
            .size_full()
            .p_2()
            .children(commit.map(|commit| render_commit(commit, cx).mt_neg_2()))
            .child(div().flex_1().min_h_0().child(diff))
    }
}
