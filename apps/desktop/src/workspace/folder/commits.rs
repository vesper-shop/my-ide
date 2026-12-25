use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use ::git::Repository;

use super::{Folder, Page};
use crate::actions::{self, Discard, RestoreStash, Stash, ToggleChanges, UndoCommit};
use crate::workspace::choices::{Choice, choose};

impl Folder {
    pub(super) fn toggle_changes(
        &mut self,
        _: &ToggleChanges,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Page::Changes(_) = self.page {
            self.show_page(Page::Files, window, cx);
        } else {
            self.show_changes(window, cx);
        }
    }

    pub(super) fn show_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(changes) = self.repository_changes(window, cx) {
            self.sidebar_shown = true;
            self.show_page(Page::Changes(changes), window, cx);
        }
    }

    pub(super) fn commit(
        &mut self,
        _: &actions::Commit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(changes) = self.changes.clone() else {
            return;
        };
        if let Some(operation) = changes.read(cx).status().operation {
            return self.resume(operation, window, cx);
        }
        let Some((message, chosen)) = changes.read(cx).draft(cx) else {
            return;
        };
        self.worktree_task(
            window,
            cx,
            move |repository| repository.commit(&message, &chosen),
            move |_, (), window, cx| {
                changes.update(cx, |changes, cx| changes.set_message("", window, cx));
            },
        );
    }

    pub(super) fn undo_commit(
        &mut self,
        _: &UndoCommit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.worktree_task(
            window,
            cx,
            Repository::undo_commit,
            |this, message, window, cx| {
                this.show_changes(window, cx);
                if let Some(changes) = &this.changes {
                    changes.update(cx, |changes, cx| changes.set_message(&message, window, cx));
                }
            },
        );
    }

    pub(super) fn discard(&mut self, _: &Discard, window: &mut Window, cx: &mut Context<Self>) {
        let Page::Changes(changes) = &self.page else {
            return self.show_changes(window, cx);
        };
        let chosen: Vec<_> = changes.read(cx).chosen().cloned().collect();
        if chosen.is_empty() {
            return;
        }
        let question = match &chosen[..] {
            [change] => format!("Discard the changes to “{}”?", change.path),
            _ => format!("Discard the changes to {} files?", chosen.len()),
        };
        let detail = "New files are deleted. This cannot be undone.";
        self.confirm(
            &question,
            detail,
            "Discard",
            window,
            cx,
            |this, window, cx| {
                let discard = move |repository: &Repository| repository.discard(&chosen);
                this.worktree_task(window, cx, discard, |_, (), _, _| {});
            },
        );
    }

    pub(super) fn stash(&mut self, _: &Stash, window: &mut Window, cx: &mut Context<Self>) {
        self.worktree_task(window, cx, Repository::stash, |_, (), window, cx| {
            window.push_notification(Notification::success("Changes stashed"), cx);
        });
    }

    pub(super) fn show_stashes(
        &mut self,
        _: &RestoreStash,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.git_task(window, cx, Repository::stashes, |_, stashes, window, cx| {
            let choices = stashes.into_iter().map(|stash| Choice {
                name: stash.subject.into(),
                note: stash.age.into(),
                is_current: false,
                value: stash.id,
            });
            let restore = |this: &mut Self, id: String, window: &mut _, cx: &mut Context<Self>| {
                let restore = move |repository: &Repository| repository.restore_stash(&id);
                this.worktree_task(window, cx, restore, |_, (), _, _| {});
            };
            choose(
                "Restore stash",
                choices.collect(),
                None,
                restore,
                window,
                cx,
            );
        });
    }
}
