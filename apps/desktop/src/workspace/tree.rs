use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use git::Kind;
use gpui_kit::assets::IconName;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState, tree};
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::file_icon::file_icon;
use crate::actions::REVEAL;
use crate::editor::Jump;
use crate::theme::change_color;

pub struct FileTree {
    root: PathBuf,
    expanded: HashSet<PathBuf>,
    ignored: HashSet<SharedString>,
    changed: HashMap<SharedString, Kind>,
    state: Entity<TreeState>,
}

impl EventEmitter<Jump> for FileTree {}

fn id(path: &Path) -> SharedString {
    // Git and the file list write `/` on Windows too.
    let path: PathBuf = path.components().collect();
    path.to_string_lossy().into_owned().into()
}

/// Reads only the expanded folders, so a large project opens at once.
fn items(
    folder: &Path,
    expanded: &HashSet<PathBuf>,
    ignored: &mut HashSet<SharedString>,
) -> Vec<TreeItem> {
    let is_ignored = ignored.contains(&id(folder));
    let entries = match project::entries(folder) {
        Ok(entries) => entries,
        Err(error) => {
            let id = id(&folder.join("error"));
            return vec![TreeItem::new(id, error.to_string()).disabled(true)];
        }
    };
    let items = entries.into_iter().map(|entry| {
        let id = id(&entry.path);
        if is_ignored || entry.is_ignored {
            ignored.insert(id.clone());
        }
        let item = TreeItem::new(id, entry.name).folder(entry.is_dir);
        if entry.is_dir && expanded.contains(&entry.path) {
            item.expanded(true)
                .children(items(&entry.path, expanded, ignored))
        } else {
            item
        }
    });
    items.collect()
}

impl FileTree {
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let expanded = HashSet::new();
        let mut ignored = HashSet::new();
        let items = items(&root, &expanded, &mut ignored);
        let state = cx.new(|cx| TreeState::new(cx).items(items));
        cx.subscribe(&state, |this, _, event, cx| match event {
            TreeEvent::Expanded(id) => {
                this.expanded.insert(PathBuf::from(id.as_str()));
                this.reload(cx);
            }
            TreeEvent::Collapsed(id) => {
                this.expanded.remove(Path::new(id.as_str()));
            }
        })
        .detach();
        Self {
            root,
            expanded,
            ignored,
            changed: HashMap::new(),
            state,
        }
    }

    pub fn set_changed(
        &mut self,
        files: impl Iterator<Item = (PathBuf, Kind)>,
        cx: &mut Context<Self>,
    ) {
        self.changed = files.map(|(path, kind)| (id(&path), kind)).collect();
        cx.notify();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        // A folder deleted while it was expanded must not come back expanded.
        self.expanded.retain(|folder| folder.is_dir());
        self.ignored.clear();
        let items = items(&self.root, &self.expanded, &mut self.ignored);
        self.state.update(cx, |state, cx| {
            let selected = state.selected_item().map(|item| item.id.clone());
            state.set_items(items, cx);
            let index = selected.and_then(|id| state.index_of(&id));
            state.set_selected_index(index, cx);
        });
    }

    pub fn reveal(&mut self, file: &Path, cx: &mut Context<Self>) {
        let parents = file.ancestors().skip(1);
        let parents = parents.take_while(|folder| *folder != self.root);
        let missing: Vec<_> = parents
            .filter(|folder| !self.expanded.contains(*folder))
            .map(Path::to_path_buf)
            .collect();
        if !missing.is_empty() {
            self.expanded.extend(missing);
            self.reload(cx);
        }
        self.state.update(cx, |state, cx| {
            let index = state.index_of(&id(file));
            state.set_selected_index(index, cx);
            if let Some(index) = index {
                state.scroll_to_item(index, ScrollStrategy::Nearest);
            }
        });
    }
}

fn file_menu(menu: PopupMenu, path: &Path, root: &Path) -> PopupMenu {
    let item = |label, path: &Path, run: fn(&Path, &mut App)| {
        let path = path.to_path_buf();
        PopupMenuItem::new(label).on_click(move |_, _, cx| run(&path, cx))
    };
    let copy = |path: &Path, cx: &mut App| {
        cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()))
    };
    let relative = path.strip_prefix(root).unwrap_or(path);
    menu.item(item(REVEAL, path, |path, cx| cx.reveal_path(path)))
        .item(item("Open with Default App", path, |path, cx| {
            cx.open_with_system(path)
        }))
        .separator()
        .item(item("Copy Path", path, copy))
        .item(item("Copy Relative Path", relative, copy))
}

impl Render for FileTree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let root = self.root.clone();
        div()
            .size_full()
            .pb_2()
            // The tree toggles folders on this action and stops it there; files come first.
            .capture_action(cx.listener(|this, _: &Confirm, _, cx| {
                if let Some(entry) = this.state.read(cx).selected_entry()
                    && !entry.is_folder()
                {
                    let path = PathBuf::from(entry.item().id.as_str());
                    cx.emit(Jump { path, place: None });
                }
            }))
            .child(
                tree(&self.state, move |index, entry, is_selected, window, cx| {
                    let item = entry.item();
                    let icon = match (entry.is_folder(), entry.is_expanded()) {
                        (true, true) => IconName::FolderOpen,
                        (true, false) => IconName::Folder,
                        (false, _) => file_icon(&item.label),
                    };
                    let tree = this.read(cx);
                    let is_ignored = tree.ignored.contains(&item.id);
                    let color = match tree.changed.get(&item.id) {
                        Some(kind) => change_color(*kind, cx),
                        None if is_selected => cx.theme().foreground,
                        None => cx.theme().sidebar_foreground,
                    };
                    let row = ListItem::new(index)
                        .py_0()
                        .h(px(30.0))
                        .mx_2()
                        .pr_2()
                        .pl(px(8.0) + px(16.0) * entry.depth())
                        .rounded(cx.theme().radius)
                        .text_sm()
                        .text_color(color)
                        .when(is_ignored, |row| row.opacity(0.5))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Icon::new(icon)
                                        .flex_none()
                                        .size_4()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(div().flex_1().truncate().child(item.label.clone())),
                        );
                    if entry.is_folder() {
                        return row;
                    }
                    let path = PathBuf::from(item.id.as_str());
                    row.on_click(window.listener_for(&this, move |_, _, _, cx| {
                        let path = path.clone();
                        cx.emit(Jump { path, place: None })
                    }))
                })
                .context_menu(move |_, entry, menu, _, _| {
                    file_menu(menu, Path::new(entry.item().id.as_str()), &root)
                }),
            )
    }
}
