use std::collections::HashSet;
use std::ops::Range;

use git::{Change, Operation, Repository, Status};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::diff::DiffFile;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::Patch;
use super::changed_file::changed_file;
use crate::actions;
use crate::editor::Jump;

pub struct Changes {
    repository: Repository,
    status: Status,
    problem: Option<SharedString>,
    left_out: HashSet<String>,
    message: Entity<TextareaState>,
    patch: Entity<Patch>,
    is_open: bool,
    is_busy: bool,
    reading: Task<()>,
}

impl EventEmitter<Jump> for Changes {}

impl Changes {
    pub fn new(repository: Repository, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| TextareaState::new(window, cx).placeholder("Message"));
        cx.subscribe(&message, |_, _, event, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        })
        .detach();
        let mut changes = Self {
            repository,
            status: Status::default(),
            problem: None,
            left_out: HashSet::new(),
            message,
            patch: cx.new(Patch::new),
            is_open: false,
            is_busy: false,
            reading: Task::ready(()),
        };
        changes.reload(cx);
        changes
    }

    pub fn repository(&self) -> &Repository {
        &self.repository
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn is_busy(&self) -> bool {
        self.is_busy
    }

    pub fn patch(&self) -> &Entity<Patch> {
        &self.patch
    }

    pub fn set_open(&mut self, is_open: bool, cx: &mut Context<Self>) {
        self.is_open = is_open;
        if is_open {
            self.reload(cx);
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (repository, is_open) = (self.repository.clone(), self.is_open);
        let read = cx.background_spawn(async move {
            let status = repository.status()?;
            let patch = is_open.then(|| repository.patch()).transpose()?;
            let files = patch.map(|patch| DiffFile::parse(&patch)).transpose()?;
            anyhow::Ok((status, files))
        });
        self.reading = cx.spawn(async move |this, cx| {
            let read = read.await;
            this.update(cx, |this, cx| {
                match read {
                    Ok((status, files)) => {
                        this.problem = None;
                        this.status = status;
                        let changes = &this.status.changes;
                        this.left_out
                            .retain(|path| changes.iter().any(|change| change.path == *path));
                        if let Some(files) = files {
                            this.patch
                                .update(cx, |patch, cx| patch.show(None, files, cx));
                        }
                    }
                    Err(error) => this.problem = Some(format!("{error:#}").into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    pub fn work<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Repository) -> anyhow::Result<T> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Option<anyhow::Result<T>>> {
        if self.is_busy {
            return Task::ready(None);
        }
        self.is_busy = true;
        cx.notify();
        let repository = self.repository.clone();
        let result = cx.background_spawn(async move { work(&repository) });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                cx.notify();
            })
            .ok()?;
            Some(result)
        })
    }

    pub fn chosen(&self) -> impl Iterator<Item = &Change> {
        let changes = self.status.changes.iter();
        changes.filter(|change| !self.left_out.contains(&change.path))
    }

    pub fn draft(&self, cx: &App) -> Option<(String, Vec<Change>)> {
        let message = self.message.read(cx).value().trim().to_string();
        let chosen: Vec<_> = self.chosen().cloned().collect();
        (!message.is_empty() && !chosen.is_empty()).then_some((message, chosen))
    }

    pub fn set_message(&self, message: &str, window: &mut Window, cx: &mut App) {
        let message = message.to_string();
        self.message
            .update(cx, |state, cx| state.set_value(message, window, cx));
    }

    fn choose(&mut self, path: String, is_chosen: bool, cx: &mut Context<Self>) {
        if is_chosen {
            self.left_out.remove(&path);
        } else {
            self.left_out.insert(path);
        }
        cx.notify();
    }

    fn choose_all(&mut self, are_chosen: bool, cx: &mut Context<Self>) {
        self.left_out.clear();
        if !are_chosen {
            let paths = self.status.changes.iter().map(|change| change.path.clone());
            self.left_out.extend(paths);
        }
        cx.notify();
    }

    fn render_row(&self, change: &Change, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let Change { path, kind, .. } = change;
        let checkbox = Checkbox::new(SharedString::from(format!("choose {path}")))
            .accessibility_label(format!("Commit {path}"))
            .checked(!self.left_out.contains(path))
            .on_click({
                let path = path.clone();
                cx.listener(move |this, checked, _, cx| this.choose(path.clone(), *checked, cx))
            });
        let label = changed_file(path, *kind, cx).flex_1().min_w_0();
        let (path, file) = (path.clone(), self.repository.root().join(path));
        ListItem::new(SharedString::from(path.clone()))
            .accessibility_label(path.clone())
            .h(px(30.0))
            .mx_2()
            .px_2()
            .rounded(cx.theme().radius)
            .child(h_flex().gap_2().child(checkbox).child(label))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.click_count() > 1 {
                    let path = file.clone();
                    return cx.emit(Jump { path, place: None });
                }
                this.patch
                    .update(cx, |patch, cx| patch.scroll_to(&path, cx));
            }))
    }

    fn render_rows(&mut self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<Div> {
        let changes = self.status.changes[rows].to_vec();
        let rows = changes.iter();
        // The list lays out a row as wide as its content.
        rows.map(|change| div().w_full().child(self.render_row(change, cx)))
            .collect()
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let (count, chosen) = (self.status.changes.len(), self.chosen().count());
        let all = Checkbox::new("choose all")
            .accessibility_label("Commit every file")
            .checked(chosen == count)
            .indeterminate(chosen > 0 && chosen < count)
            .on_click(cx.listener(|this, checked, _, cx| this.choose_all(*checked, cx)));
        let header = h_flex().flex_none().h(px(30.0)).mx_2().px_2().gap_2();
        let header = header.child(all).child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(file_count(count)),
        );
        let rows = uniform_list(
            "changes",
            count,
            cx.processor(|this, rows, _, cx| this.render_rows(rows, cx)),
        );
        let list = v_flex().size_full().child(header);
        list.child(rows.flex_1()).into_any_element()
    }

    fn render_operation(&self, operation: Operation) -> impl IntoElement + use<> {
        let label = match operation {
            Operation::Merge => "Continue merge",
            Operation::Rebase => "Continue rebase",
        };
        let button = |id, label, action: &dyn Action| {
            let clicked = action.boxed_clone();
            Button::new(id)
                .small()
                .w_full()
                .label(label)
                .disabled(self.is_busy)
                .on_click(move |_, window, cx| window.dispatch_action(clicked.boxed_clone(), cx))
        };
        v_flex()
            .flex_none()
            .p_2()
            .gap_2()
            .child(button("continue", label, &actions::Commit).primary())
            .child(button("abort", "Abort", &actions::Abort).ghost())
    }

    fn render_draft(&self, cx: &App) -> impl IntoElement + use<> {
        let message = Textarea::new(&self.message)
            .aria_label("Commit message")
            .appearance(false)
            .h(px(84.0));
        let commit = Button::new("commit")
            .primary()
            .small()
            .w_full()
            .label(match self.chosen().count() {
                0 => "Commit".into(),
                chosen => format!("Commit {}", file_count(chosen)),
            })
            .loading(self.is_busy)
            .disabled(self.is_busy || self.draft(cx).is_none())
            .tooltip_with_action("Commit", &actions::Commit, Some("Changes > Input"))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(actions::Commit), cx));
        v_flex()
            .flex_none()
            .p_2()
            .gap_2()
            .child(
                div()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().background)
                    .text_sm()
                    .child(message),
            )
            .child(commit)
    }
}

impl Focusable for Changes {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.message.focus_handle(cx)
    }
}

impl Render for Changes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = match &self.problem {
            Some(problem) => note(problem.clone(), cx),
            None if self.status.changes.is_empty() => note("No changes".into(), cx),
            None => self.render_list(cx),
        };
        let page = v_flex()
            .size_full()
            .key_context("Changes")
            .child(div().flex_1().min_h_0().child(list));
        match self.status.operation {
            // The keys still go to the message, which is not shown then.
            Some(operation) => page
                .track_focus(&self.message.focus_handle(cx))
                .child(self.render_operation(operation)),
            None => page.child(self.render_draft(cx)),
        }
    }
}

fn note(text: SharedString, cx: &App) -> AnyElement {
    let note = div().px_4().py_2().text_sm().child(text);
    note.text_color(cx.theme().muted_foreground)
        .into_any_element()
}

pub fn file_count(count: usize) -> String {
    match count {
        1 => "1 file".into(),
        _ => format!("{count} files"),
    }
}
