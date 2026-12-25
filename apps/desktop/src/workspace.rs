mod choices;
mod file_icon;
mod finder;
mod folder;
mod git;
mod output;
mod places;
mod recent;
mod search;
mod start;
mod tabs;
#[cfg(test)]
mod tests;
mod tree;

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, Sizable, TitleBar, WindowExt, v_flex};
use gpui_kit::*;

use self::choices::{Choice, choose};
use self::folder::Folder;
pub use self::recent::Recent;
use self::start::{Chosen, Start};
use crate::actions::{CloseTab, Open, SwitchProject};

pub struct Workspace {
    /// Those that were open in this window, the shown one last. They keep their tabs and what runs.
    folders: Vec<Entity<Folder>>,
    start: Entity<Start>,
    recent: Recent,
    focus: FocusHandle,
}

pub struct Switched(pub PathBuf);

impl EventEmitter<Switched> for Workspace {}

impl Workspace {
    pub fn new(recent: Recent, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let start = cx.new(|_| Start::new(recent.folders()));
        cx.subscribe_in(&start, window, |this, _, Chosen(folder), window, cx| {
            this.open(folder, window, cx)
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if let Some(folder) = this.folders.last()
                && window.is_window_active()
            {
                folder.update(cx, |folder, cx| folder.reload(window, cx));
            }
        })
        .detach();
        Self {
            folders: Vec::new(),
            start,
            recent,
            focus,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    /// The folder open here that `path` is, or is a file of.
    pub fn owner(&self, path: &Path, cx: &App) -> Option<PathBuf> {
        let mut roots = self.folders.iter().map(|folder| folder.read(cx).root());
        let owner = roots.find(|root| path == *root || (path.is_file() && path.starts_with(root)));
        owner.map(Path::to_path_buf)
    }

    pub fn unsaved(&self, cx: &App) -> usize {
        let folders = self.folders.iter();
        folders.map(|folder| folder.read(cx).unsaved(cx)).sum()
    }

    pub fn open(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let folder = if path.is_dir() {
            Some(path)
        } else {
            path.parent()
        };
        let Some(folder) = folder else { return };
        let root = self.owner(path, cx).unwrap_or_else(|| {
            let repository = ::git::Repository::containing(folder).filter(|_| !path.is_dir());
            repository.map_or(folder.into(), |repository| repository.root().into())
        });
        let folder = self.enter(root, window, cx);
        if !path.is_dir() {
            folder.update(cx, |folder, cx| folder.open(path.into(), window, cx));
        }
    }

    pub fn enter(
        &mut self,
        root: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Folder> {
        if let Err(error) = self.recent.push(&root) {
            let error = Notification::error(error.to_string());
            window.push_notification(error.title("Could not keep the recent folders"), cx);
        }
        let mut folders = self.folders.iter();
        let folder = match folders.position(|folder| folder.read(cx).root() == root) {
            Some(index) => {
                let folder = self.folders.remove(index);
                folder.update(cx, |folder, cx| folder.reload(window, cx));
                folder
            }
            None => cx.new(|cx| Folder::new(root, window, cx)),
        };
        window.focus(&folder.focus_handle(cx), cx);
        self.folders.push(folder.clone());
        cx.notify();
        folder
    }

    fn show_projects(&mut self, _: &SwitchProject, window: &mut Window, cx: &mut Context<Self>) {
        let mut folders = match self.recent.folders() {
            Ok(folders) => folders,
            Err(error) => {
                let error = Notification::error(error.to_string());
                let error = error.title("Could not read the recent folders");
                return window.push_notification(error, cx);
            }
        };
        let current = self.folders.last();
        folders.retain(|folder| current.is_none_or(|it| it.read(cx).root() != folder));
        let choices = folders.into_iter().map(|folder| Choice {
            name: recent::name(&folder).into(),
            note: recent::location(&folder).into(),
            value: Some(folder),
        });
        let open = Choice {
            name: "Open…".into(),
            note: "in its own window".into(),
            value: None,
        };
        let choices = choices.chain([open]).collect();
        choose("Switch project", choices, None, Self::switch, window, cx);
    }

    fn switch(&mut self, folder: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        match folder {
            Some(folder) => cx.emit(Switched(folder)),
            None => window.dispatch_action(Box::new(Open), cx),
        }
    }
}

fn title_bar() -> TitleBar {
    TitleBar::new().h(px(40.0)).bg(transparent_black())
}

fn tool(
    id: &'static str,
    icon: IconName,
    tooltip: &'static str,
    action: &(impl Action + Clone),
) -> Button {
    let clicked = action.clone();
    Button::new(id)
        .icon(icon)
        .ghost()
        .small()
        .accessibility_label(tooltip)
        .tooltip_with_action(tooltip, action, None)
        .on_click(move |_, window, cx| window.dispatch_action(clicked.boxed_clone(), cx))
}

fn show_dialog<V: Render + Focusable>(view: Entity<V>, window: &mut Window, cx: &mut App) {
    let focus = view.focus_handle(cx);
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .close_button(false)
            .w(px(640.0))
            .p_0()
            .child(view.clone())
    });
    window.focus(&focus, cx);
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match self.folders.last() {
            Some(folder) => recent::name(folder.read(cx).root()),
            None => "IDE".into(),
        };
        window.set_window_title(&title);
        let view = v_flex()
            .size_full()
            .track_focus(&self.focus)
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().foreground);
        match self.folders.last() {
            Some(folder) => view
                .on_action(cx.listener(Self::show_projects))
                .child(folder.clone()),
            None => view
                .on_action(|_: &CloseTab, window, _| window.remove_window())
                .child(title_bar())
                .child(div().flex_1().min_h_0().child(self.start.clone())),
        }
    }
}
