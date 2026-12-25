use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Disableable, Selectable, WindowExt, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use ::git::Repository;

use super::{Folder, Page};
use crate::actions::{Pull, Push, ShowBranches, ShowHistory};
use crate::workspace::git::{Changes, History, Patch};
use crate::workspace::tool;

impl Folder {
    pub(super) fn find_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repository) = Repository::containing(&self.root) else {
            return;
        };
        let changes = cx.new(|cx| Changes::new(repository, window, cx));
        self.tabs
            .update(cx, |tabs, cx| tabs.follow(&changes, window, cx));
        cx.observe(&changes, |this, changes, cx| {
            let changes = changes.read(cx);
            let root = changes.repository().root();
            let files = changes.status().changes.iter();
            let files: Vec<_> = files
                .map(|file| (root.join(&file.path), file.kind))
                .collect();
            this.tree
                .update(cx, |tree, cx| tree.set_changed(files.into_iter(), cx));
            cx.notify();
        })
        .detach();
        self.changes = Some(changes);
    }

    pub(super) fn reload_git(&self, cx: &mut App) {
        if let Some(changes) = &self.changes {
            changes.update(cx, Changes::reload);
        }
        if let Page::History(history) = &self.page {
            history.update(cx, History::reload);
        }
    }

    pub(super) fn repository_changes(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<Changes>> {
        if self.changes.is_none() {
            let note = Notification::new().message("This folder is not in a Git repository.");
            window.push_notification(note, cx);
        }
        self.changes.clone()
    }

    pub(super) fn git_task<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Repository) -> anyhow::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(changes) = self.repository_changes(window, cx) else {
            return;
        };
        let result = changes.update(cx, |changes, cx| changes.work(work, cx));
        cx.spawn_in(window, async move |this, cx| {
            let Some(result) = result.await else { return };
            this.update_in(cx, |this, window, cx| match result {
                Ok(value) => done(this, value, window, cx),
                Err(error) => {
                    let error = Notification::error(format!("{error:#}"));
                    window.push_notification(error.title("Git"), cx);
                    // What failed halfway can have changed the files.
                    this.reload(window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn worktree_task<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Repository) -> anyhow::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.after_save(window, cx, |this, window, cx| {
            this.git_task(window, cx, work, |this, value, window, cx| {
                this.reload(window, cx);
                done(this, value, window, cx);
            });
        });
    }

    pub(super) fn git_actions(&self, view: Div, window: &Window, cx: &mut Context<Self>) -> Div {
        let view = view
            .on_action(cx.listener(Self::toggle_changes))
            .on_action(cx.listener(Self::commit))
            .on_action(cx.listener(Self::undo_commit))
            .on_action(cx.listener(Self::discard))
            .on_action(cx.listener(Self::stash))
            .on_action(cx.listener(Self::show_stashes))
            .on_action(cx.listener(Self::show_history))
            .on_action(cx.listener(Self::show_file_history))
            .on_action(cx.listener(Self::fetch))
            .on_action(cx.listener(Self::pull))
            .on_action(cx.listener(Self::push))
            .on_action(cx.listener(Self::show_branches))
            .on_action(cx.listener(Self::merge_branch))
            .on_action(cx.listener(Self::delete_branch))
            .on_action(cx.listener(Self::abort));
        let Some(patch) = self.patch(cx) else {
            return view;
        };
        view.on_action(window.listener_for(patch, Patch::next_change))
            .on_action(window.listener_for(patch, Patch::previous_change))
            .on_action(window.listener_for(patch, Patch::toggle_split))
    }

    pub(super) fn render_git_bar(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let changes = self.changes.as_ref()?.read(cx);
        let (status, is_busy) = (changes.status(), changes.is_busy());
        let counted = |button: Button, count: usize| match count {
            0 => button,
            _ => button.label(count.to_string()),
        };
        let icon = IconName::GitBranch;
        let branch = tool("branch", icon, "Switch branch", &ShowBranches);
        let branch = branch
            .label(status.branch.clone())
            .max_w_full()
            .loading(is_busy);
        let pull = tool("pull", IconName::ArrowDown, "Pull", &Pull).disabled(is_busy);
        let push = tool("push", IconName::ArrowUp, "Push", &Push).disabled(is_busy);
        let icon = IconName::FileDiff;
        let history = tool("history", icon, "Changes and history", &ShowHistory);
        let history = history.selected(!matches!(self.page, Page::Files));
        let bar = h_flex()
            .flex_none()
            .h(px(40.0))
            .px_2()
            .gap_1()
            .child(h_flex().flex_1().min_w_0().child(branch))
            .when(status.upstream.is_some(), |bar| {
                bar.child(counted(pull, status.behind))
            })
            .when(status.has_remote, |bar| {
                bar.child(counted(push, status.ahead))
            })
            .child(counted(history, status.changes.len()));
        Some(bar)
    }
}
