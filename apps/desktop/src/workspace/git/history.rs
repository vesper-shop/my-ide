use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use git::{Commit, Kind, Repository};
use gpui_kit::assets::IconName;
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::component::diff::{DiffFile, DiffFileStatus};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::{
    ActiveTheme, Icon, VirtualListScrollHandle, h_flex, v_flex, v_virtual_list,
};
use gpui_kit::*;

use super::Patch;
use super::changed_file::changed_file;
use super::changes::file_count;
use crate::editor::Jump;

const COMMITS: usize = 10_000;

pub struct History {
    repository: Repository,
    /// Only what changed this file is listed.
    file: Option<PathBuf>,
    /// The file that a patch opens at, by its path in the repository.
    current: Option<String>,
    revisions: Vec<Revision>,
    selected: usize,
    is_folded: bool,
    rows: Vec<Row>,
    row_sizes: Rc<Vec<Size<Pixels>>>,
    query: Entity<InputState>,
    patch: Entity<Patch>,
    problem: Option<SharedString>,
    scroll: VirtualListScrollHandle,
    reading: Task<()>,
    comparing: Task<()>,
}

#[derive(Clone)]
enum Revision {
    /// The number of files that differ from the last commit.
    Uncommitted(usize),
    Commit(Commit),
}

impl Revision {
    fn commit(&self) -> Option<&Commit> {
        match self {
            Self::Uncommitted(_) => None,
            Self::Commit(commit) => Some(commit),
        }
    }

    fn matches(&self, query: &str) -> bool {
        let Some(commit) = self.commit() else {
            return query.is_empty();
        };
        let mut fields = [&commit.subject, &commit.author, &commit.refs, &commit.id].into_iter();
        fields.any(|field| field.to_lowercase().contains(query))
    }
}

enum Row {
    Revision(usize),
    /// One that the selected revision changed.
    File(usize),
}

impl EventEmitter<Jump> for History {}

impl History {
    pub fn new(
        repository: Repository,
        file: Option<PathBuf>,
        current: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = match file.as_deref().and_then(Path::file_name) {
            Some(name) => format!("Search history of {}", name.display()),
            None => "Search history".into(),
        };
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        cx.subscribe(&query, |this, _, event, cx| match event {
            InputEvent::Change => this.arrange(cx),
            InputEvent::PressEnter { .. } => this.toggle_files(cx),
            _ => {}
        })
        .detach();
        let current = current.and_then(|file| project::relative(repository.root(), file));
        let mut history = Self {
            repository,
            file,
            current,
            revisions: Vec::new(),
            selected: 0,
            is_folded: false,
            rows: Vec::new(),
            row_sizes: Rc::default(),
            query,
            patch: cx.new(Patch::new),
            problem: None,
            scroll: VirtualListScrollHandle::new(),
            reading: Task::ready(()),
            comparing: Task::ready(()),
        };
        history.reload(cx);
        history
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn patch(&self) -> &Entity<Patch> {
        &self.patch
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (repository, file) = (self.repository.clone(), self.file.clone());
        let read = cx.background_spawn(async move {
            let changes = repository.status()?.changes;
            let mut paths = changes.iter().map(|it| repository.root().join(&it.path));
            let is_listed = match &file {
                Some(file) => paths.any(|path| path == *file),
                None => !changes.is_empty(),
            };
            let changes = is_listed.then_some(Revision::Uncommitted(changes.len()));
            let commits = repository.log(COMMITS, file.as_deref())?.into_iter();
            let revisions = changes.into_iter().chain(commits.map(Revision::Commit));
            anyhow::Ok(revisions.collect())
        });
        self.reading = cx.spawn(async move |this, cx| {
            let read = read.await;
            this.update(cx, |this, cx| match read {
                Ok(revisions) => this.set_revisions(revisions, cx),
                Err(error) => this.fail(error, cx),
            })
            .ok();
        });
    }

    fn set_revisions(&mut self, revisions: Vec<Revision>, cx: &mut Context<Self>) {
        let is_selected = |revision: &Revision| {
            let selected = self.revisions.get(self.selected);
            selected.is_some_and(|selected| is_same(selected.commit(), revision.commit()))
        };
        let selected = revisions.iter().position(is_selected);
        self.problem = None;
        self.revisions = revisions;
        match selected {
            Some(index) => {
                self.selected = index;
                self.arrange(cx);
                // A commit stays as it is.
                if let Revision::Uncommitted(_) = self.revisions[index] {
                    self.compare(false, cx);
                }
            }
            None => self.select(0, cx),
        }
    }

    fn fail(&mut self, error: anyhow::Error, cx: &mut Context<Self>) {
        self.problem = Some(format!("{error:#}").into());
        cx.notify();
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        self.arrange(cx);
        let mut rows = self.rows.iter();
        if let Some(row) = rows.position(|row| matches!(row, Row::Revision(i) if *i == index)) {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        self.compare(true, cx);
    }

    fn compare(&mut self, is_new: bool, cx: &mut Context<Self>) {
        let Some(revision) = self.revisions.get(self.selected) else {
            return;
        };
        let (repository, commit) = (self.repository.clone(), revision.commit().cloned());
        let read = cx.background_spawn(async move {
            let patch = match &commit {
                Some(commit) => repository.commit_patch(&commit.id)?,
                None => repository.patch()?,
            };
            anyhow::Ok((commit, DiffFile::parse(&patch)?))
        });
        self.comparing = cx.spawn(async move |this, cx| {
            let read = read.await;
            this.update(cx, |this, cx| match read {
                Ok((commit, files)) => {
                    this.problem = None;
                    this.patch.update(cx, |patch, cx| {
                        patch.show(commit, files, cx);
                        if let Some(current) = this.current.as_ref().filter(|_| is_new) {
                            patch.scroll_to(current, cx);
                        }
                    });
                    this.arrange(cx);
                }
                Err(error) => this.fail(error, cx),
            })
            .ok();
        });
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().trim().to_lowercase();
        let patch = self.patch.read(cx);
        self.rows.clear();
        for (i, revision) in self.revisions.iter().enumerate() {
            if !revision.matches(&query) {
                continue;
            }
            self.rows.push(Row::Revision(i));
            // The patch still shows the previous revision while Git reads this one.
            let is_open = i == self.selected && !self.is_folded;
            if is_open && is_same(patch.commit(), revision.commit()) {
                let files = 0..patch.files(cx).len();
                self.rows.extend(files.map(Row::File));
            }
        }
        let sizes = self.rows.iter().map(|row| match row {
            Row::Revision(_) => size(px(0.0), px(48.0)),
            Row::File(_) => size(px(0.0), px(30.0)),
        });
        self.row_sizes = Rc::new(sizes.collect());
        cx.notify();
    }

    fn toggle_files(&mut self, cx: &mut Context<Self>) {
        self.is_folded = !self.is_folded;
        self.arrange(cx);
    }

    fn listed(&self) -> impl DoubleEndedIterator<Item = usize> {
        self.rows.iter().filter_map(|row| match row {
            Row::Revision(index) => Some(*index),
            Row::File(_) => None,
        })
    }

    fn select_next(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        let next = self.listed().find(|index| *index > self.selected);
        if let Some(next) = next {
            self.select(next, cx);
        }
    }

    fn select_previous(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let previous = self.listed().rfind(|index| *index < self.selected);
        if let Some(previous) = previous {
            self.select(previous, cx);
        }
    }

    fn render_revision(&self, index: usize, cx: &mut Context<Self>) -> ListItem {
        let (title, note) = match &self.revisions[index] {
            Revision::Uncommitted(count) => ("Uncommitted changes".into(), file_count(*count)),
            Revision::Commit(commit) => (
                SharedString::from(commit.subject.replace('`', "")),
                format!("{}, {}", commit.author, commit.age),
            ),
        };
        let (is_selected, theme) = (index == self.selected, cx.theme());
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .child(div().truncate().text_sm().child(title.clone()))
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(note),
            );
        let arrow = is_selected.then(|| {
            let arrow = Icon::new(match self.is_folded {
                true => IconName::ChevronRight,
                false => IconName::ChevronDown,
            });
            arrow.size_4().text_color(theme.muted_foreground)
        });
        ListItem::new(("revision", index))
            .accessibility_label(title)
            .selected(is_selected)
            .h(px(48.0))
            .mx_2()
            .px_2()
            .rounded(theme.radius)
            .text_color(match is_selected {
                true => theme.foreground,
                false => theme.sidebar_foreground,
            })
            .child(h_flex().gap_2().child(text).children(arrow))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if index != this.selected {
                    this.select(index, cx);
                } else if event.click_count() == 1 {
                    this.toggle_files(cx);
                }
            }))
    }

    fn render_file(&self, index: usize, cx: &mut Context<Self>) -> ListItem {
        let file = &self.patch.read(cx).files(cx)[index];
        let kind = match file.status() {
            DiffFileStatus::Added => Kind::Added,
            DiffFileStatus::Deleted => Kind::Deleted,
            _ => Kind::Modified,
        };
        let path = file.path().clone();
        ListItem::new(("file", index))
            .accessibility_label(path.clone())
            .h(px(30.0))
            .mx_2()
            .pl_4()
            .pr_2()
            .rounded(cx.theme().radius)
            .child(changed_file(&path, kind, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.click_count() > 1 {
                    let path = this.repository.root().join(&*path);
                    return cx.emit(Jump { path, place: None });
                }
                this.patch
                    .update(cx, |patch, cx| patch.scroll_to(&path, cx));
            }))
    }

    fn render_rows(&mut self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<Div> {
        let rows = self.rows[rows].iter().map(|row| match row {
            Row::Revision(index) => self.render_revision(*index, cx),
            Row::File(index) => self.render_file(*index, cx),
        });
        // The list lays out a row as wide as its content.
        rows.map(|row| div().w_full().child(row)).collect()
    }
}

/// Compares only the names: the age of a commit changes while it is shown.
fn is_same(one: Option<&Commit>, other: Option<&Commit>) -> bool {
    one.map(|commit| &commit.id) == other.map(|commit| &commit.id)
}

impl Focusable for History {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = div()
            .flex_none()
            .mx_2()
            .mb_2()
            .rounded(cx.theme().radius)
            .bg(cx.theme().background)
            .child(Input::new(&self.query).appearance(false).cleanable(true));
        let is_empty = self.reading.is_ready() && self.rows.is_empty();
        let empty = is_empty.then(|| match self.revisions.is_empty() {
            true => "No commits".into(),
            false => "No matching commits".into(),
        });
        let note = self.problem.clone().or(empty).map(|note| {
            let note = div().px_4().py_2().text_sm().child(note);
            note.text_color(cx.theme().muted_foreground)
        });
        let rows = v_virtual_list(
            cx.entity(),
            "revisions",
            self.row_sizes.clone(),
            |this, rows, _, cx| this.render_rows(rows, cx),
        );
        v_flex()
            .size_full()
            .key_context("History")
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .child(query)
            .children(note)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(rows.track_scroll(&self.scroll)),
            )
    }
}
