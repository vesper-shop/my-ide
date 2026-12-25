use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use ::git::{Branch, Merged, Operation, Pulled, Repository};

use super::Folder;
use crate::actions::{Abort, DeleteBranch, Fetch, MergeBranch, Pull, Push, ShowBranches};
use crate::workspace::choices::{Choice, choose};

#[derive(Clone)]
enum Destination {
    Local(String),
    Remote(String),
    New(String),
}

type Integration = fn(&Repository, &str) -> anyhow::Result<Merged>;

impl Folder {
    pub(super) fn fetch(&mut self, _: &Fetch, window: &mut Window, cx: &mut Context<Self>) {
        self.git_task(window, cx, Repository::fetch, |this, (), window, cx| {
            window.push_notification(Notification::success("Fetched"), cx);
            this.reload(window, cx);
        });
    }

    pub(super) fn pull(&mut self, _: &Pull, window: &mut Window, cx: &mut Context<Self>) {
        self.worktree_task(window, cx, Repository::pull, |this, pulled, window, cx| {
            let message = match pulled {
                Pulled::Commits(0) => "Already up to date".to_string(),
                Pulled::Commits(1) => "Pulled 1 commit".into(),
                Pulled::Commits(count) => format!("Pulled {count} commits"),
                Pulled::Diverged => return this.show_integrations(window, cx),
            };
            window.push_notification(Notification::success(message), cx);
        });
    }

    fn show_integrations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let integrations: [(&str, &str, Integration); 2] = [
            (
                "Rebase",
                "Puts your commits after the new ones",
                Repository::rebase,
            ),
            ("Merge", "Joins both in a merge commit", Repository::merge),
        ];
        let choices = integrations.map(|(name, note, value)| Choice {
            name: name.into(),
            note: note.into(),
            is_current: false,
            value,
        });
        let title = "You and the remote both have new commits";
        let integrate =
            |this: &mut Self, work: Integration, window: &mut _, cx: &mut Context<Self>| {
                this.integrate(
                    move |repository| work(repository, "@{upstream}"),
                    window,
                    cx,
                )
            };
        choose(title, choices.into(), None, integrate, window, cx);
    }

    fn integrate(
        &mut self,
        work: impl FnOnce(&Repository) -> anyhow::Result<Merged> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.worktree_task(window, cx, work, |this, merged, window, cx| match merged {
            Merged::Done => window.push_notification(Notification::success("Merged"), cx),
            Merged::Conflicts => this.show_changes(window, cx),
        });
    }

    pub(super) fn resume(
        &mut self,
        operation: Operation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.integrate(move |repository| repository.resume(operation), window, cx);
    }

    pub(super) fn abort(&mut self, _: &Abort, window: &mut Window, cx: &mut Context<Self>) {
        let changes = self.changes.as_ref();
        let Some(operation) = changes.and_then(|it| it.read(cx).status().operation) else {
            return;
        };
        let question = match operation {
            Operation::Merge => "Abort the merge?",
            Operation::Rebase => "Abort the rebase?",
        };
        let detail = "What you resolved so far is lost.";
        self.confirm(
            question,
            detail,
            "Abort",
            window,
            cx,
            move |this, window, cx| {
                let abort = move |repository: &Repository| repository.abort(operation);
                this.worktree_task(window, cx, abort, |_, (), _, _| {});
            },
        );
    }

    pub(super) fn push(&mut self, _: &Push, window: &mut Window, cx: &mut Context<Self>) {
        self.git_task(window, cx, Repository::push, |this, (), window, cx| {
            window.push_notification(Notification::success("Pushed"), cx);
            this.reload(window, cx);
        });
    }

    pub(super) fn show_branches(
        &mut self,
        _: &ShowBranches,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.git_task(
            window,
            cx,
            Repository::branches,
            |_, mut branches, window, cx| {
                branches.sort_by_key(|branch| !branch.is_current);
                let choices = branches.into_iter().map(|branch| Choice {
                    note: note(&branch),
                    is_current: branch.is_current,
                    name: branch.name.clone().into(),
                    value: match branch.is_local() {
                        true => Destination::Local(branch.name),
                        false => Destination::Remote(branch.reference),
                    },
                });
                let typed = |name: &str| Choice {
                    name: format!("New branch “{name}”").into(),
                    note: SharedString::default(),
                    is_current: false,
                    value: Destination::New(name.into()),
                };
                let choices = choices.collect();
                choose(
                    "Switch to or create a branch",
                    choices,
                    Some(typed),
                    Self::switch,
                    window,
                    cx,
                );
            },
        );
    }

    fn switch(&mut self, branch: Destination, window: &mut Window, cx: &mut Context<Self>) {
        let switch = move |repository: &Repository| match branch {
            Destination::Local(name) => repository.switch(&name),
            Destination::Remote(reference) => repository.track(&reference),
            Destination::New(name) => repository.create_branch(&name),
        };
        self.worktree_task(window, cx, switch, |_, (), _, _| {});
    }

    pub(super) fn merge_branch(
        &mut self,
        _: &MergeBranch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let merge = |this: &mut Self, branch: Branch, window: &mut _, cx: &mut Context<Self>| {
            this.integrate(
                move |repository| repository.merge(&branch.reference),
                window,
                cx,
            )
        };
        self.choose_branch("Merge into this branch", |_| true, merge, window, cx);
    }

    pub(super) fn delete_branch(
        &mut self,
        _: &DeleteBranch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delete = |this: &mut Self, branch: Branch, window: &mut _, cx: &mut Context<Self>| {
            let delete = move |repository: &Repository| repository.delete_branch(&branch.name);
            this.git_task(window, cx, delete, |_, (), window, cx| {
                window.push_notification(Notification::success("Branch deleted"), cx)
            });
        };
        self.choose_branch("Delete branch", Branch::is_local, delete, window, cx);
    }

    fn choose_branch(
        &mut self,
        title: &'static str,
        is_offered: fn(&Branch) -> bool,
        chosen: fn(&mut Self, Branch, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.git_task(
            window,
            cx,
            Repository::branches,
            move |_, branches, window, cx| {
                let branches = branches.into_iter();
                let others = branches.filter(|branch| !branch.is_current && is_offered(branch));
                let choices = others.map(|branch| Choice {
                    name: branch.name.clone().into(),
                    note: note(&branch),
                    is_current: false,
                    value: branch,
                });
                choose(title, choices.collect(), None, chosen, window, cx);
            },
        );
    }
}

fn note(branch: &Branch) -> SharedString {
    let age = &branch.age;
    match branch.reference.strip_suffix(&format!("/{}", branch.name)) {
        Some(remote) => format!("{remote}, {age}").into(),
        None => age.into(),
    }
}
