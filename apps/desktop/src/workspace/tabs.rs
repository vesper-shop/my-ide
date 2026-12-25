use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use runner::Target;

use super::tool;
use crate::actions::{
    Back, CloseTab, Forward, GoToFile, NextTab, PreviousTab, Save, SearchFolder, ToggleSidebar,
    ToggleSource,
};
use crate::editor::{Content, Document, Editor, Followed, Jump, Picture, Place, Saved};

pub struct Shown(pub PathBuf);

pub struct Tabs {
    documents: Vec<Document>,
    current: usize,
    back: Vec<Jump>,
    forward: Vec<Jump>,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl EventEmitter<Shown> for Tabs {}
impl EventEmitter<Target> for Tabs {}
impl EventEmitter<Followed> for Tabs {}
impl EventEmitter<Saved> for Tabs {}

impl Tabs {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            documents: Vec::new(),
            current: 0,
            back: Vec::new(),
            forward: Vec::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn current(&self) -> Option<&Document> {
        self.documents.get(self.current)
    }

    pub fn editor<'a>(&self, cx: &'a App) -> Option<&'a Editor> {
        Some(self.current()?.editor()?.read(cx))
    }

    pub fn path<'a>(&'a self, cx: &'a App) -> Option<&'a Path> {
        Some(self.current()?.path(cx))
    }

    pub fn unsaved(&self, cx: &App) -> usize {
        let documents = self.documents.iter();
        documents.filter(|document| document.is_dirty(cx)).count()
    }

    pub fn reload(&self, window: &mut Window, cx: &mut App) {
        for document in &self.documents {
            document.reload(window, cx);
        }
        if let Some(editor) = self.current().and_then(Document::editor) {
            editor.update(cx, |editor, cx| editor.read_committed(cx));
        }
    }

    pub fn follow<S: EventEmitter<Jump>>(
        &mut self,
        source: &Entity<S>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(source, window, |this, _, jump: &Jump, window, cx| {
            window.close_all_dialogs(cx);
            this.open(jump.clone(), window, cx);
        })
        .detach();
    }

    fn position(&self, path: &Path, cx: &App) -> Option<usize> {
        let mut documents = self.documents.iter();
        documents.position(|document| document.path(cx) == path)
    }

    pub fn open(&mut self, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        self.load(jump, window, cx);
    }

    fn here(&self, cx: &App) -> Option<Jump> {
        Some(Jump {
            path: self.path(cx)?.into(),
            place: self.editor(cx).and_then(|editor| editor.place(cx)),
        })
    }

    fn leave(&mut self, cx: &App) {
        self.back.extend(self.here(cx));
        self.forward.clear();
    }

    pub fn go_back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.here(cx);
        self.back.pop_if(|jump| Some(&*jump) == here.as_ref());
        if let Some(jump) = self.back.pop() {
            self.forward.extend(here);
            self.load(jump, window, cx);
        }
    }

    pub fn go_forward(&mut self, _: &Forward, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(jump) = self.forward.pop() {
            self.back.extend(self.here(cx));
            self.load(jump, window, cx);
        }
    }

    fn load(&mut self, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        let Jump { path, place } = jump;
        if let Some(index) = self.position(&path, cx) {
            return self.show(index, place, window, cx);
        }
        let content = cx.background_spawn({
            let path = path.clone();
            async move { Content::read(&path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let content = content.await;
            this.update_in(cx, |this, window, cx| {
                // Another request for the same file can have been faster.
                if let Some(index) = this.position(&path, cx) {
                    return this.show(index, place, window, cx);
                }
                let document = match content {
                    Ok(Content::Text(text)) => Document::Text(this.edit(path, text, window, cx)),
                    Ok(Content::Picture(image)) => {
                        let picture = cx.new(|cx| Picture::new(image, cx));
                        // The size is shown below it.
                        cx.observe(&picture, |_, _, cx| cx.notify()).detach();
                        Document::Picture(path, picture)
                    }
                    Ok(Content::Unknown) => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let note = Notification::info("It is neither UTF-8 text nor a picture.")
                            .title(name.into_owned())
                            .action(move |_, _, cx| {
                                let path = path.clone();
                                Button::new("open").label("Open with Default App").on_click(
                                    cx.listener(move |note, _, window, cx| {
                                        cx.open_with_system(&path);
                                        note.dismiss(window, cx);
                                    }),
                                )
                            });
                        return window.push_notification(note, cx);
                    }
                    Err(error) => {
                        let error = Notification::error(error);
                        let title = format!("Could not open {}", path.display());
                        return window.push_notification(error.title(title), cx);
                    }
                };
                this.documents.push(document);
                this.show(this.documents.len() - 1, place, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn edit(
        &mut self,
        path: PathBuf,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Editor> {
        let editor = cx.new(|cx| Editor::new(path, text, window, cx));
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&editor, |_, _, target: &Target, cx| cx.emit(target.clone()))
            .detach();
        cx.subscribe(&editor, |_, _, name: &Followed, cx| cx.emit(name.clone()))
            .detach();
        cx.subscribe(&editor, |_, _, _: &Saved, cx| cx.emit(Saved))
            .detach();
        self.follow(&editor, window, cx);
        editor
    }

    fn show(
        &mut self,
        index: usize,
        place: Option<Place>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.current = index;
        cx.notify();
        let Some(document) = self.documents.get(index) else {
            return window.focus(&self.focus, cx);
        };
        self.scroll.scroll_to_item(index);
        if let Some(editor) = document.editor() {
            editor.update(cx, |editor, cx| {
                editor.read_committed(cx);
                if let Some(place) = place {
                    editor.select(place, window, cx);
                }
            });
        }
        window.focus(&document.focus_handle(cx), cx);
        cx.emit(Shown(document.path(cx).into()));
    }

    pub fn save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.current().and_then(Document::editor) {
            let saved = editor.update(cx, |editor, cx| editor.save(window, cx));
            saved.detach();
        }
    }

    pub fn toggle_source(&mut self, _: &ToggleSource, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.current().and_then(Document::editor) {
            editor.update(cx, |editor, cx| editor.toggle_source(window, cx));
        }
    }

    /// Resolves to whether every changed file was written.
    pub fn save_all(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let editors = self.documents.iter().filter_map(Document::editor);
        let dirty = editors.filter(|editor| editor.read(cx).is_dirty());
        let dirty: Vec<_> = dirty.cloned().collect();
        cx.spawn_in(window, async move |_, cx| {
            for editor in dirty {
                let saved = editor.update_in(cx, |editor, window, cx| editor.save(window, cx));
                let Ok(saved) = saved else { return false };
                if !saved.await {
                    return false;
                }
            }
            true
        })
    }

    pub fn next(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        if !self.documents.is_empty() {
            self.leave(cx);
            self.show((self.current + 1) % self.documents.len(), None, window, cx);
        }
    }

    pub fn previous(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.documents.len();
        if count > 0 {
            self.leave(cx);
            self.show((self.current + count - 1) % count, None, window, cx);
        }
    }

    pub fn close_current(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(document) = self.current() {
            self.close(document.clone(), window, cx);
        }
    }

    fn close(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        let editor = document.editor().cloned();
        let Some(editor) = editor.filter(|editor| editor.read(cx).is_dirty()) else {
            return self.remove(&document, window, cx);
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Save changes to “{}”?", editor.read(cx).name()),
            None,
            &["Save", "Don't Save", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| -> Result<()> {
            let done = match answer.await {
                Ok(0) => {
                    let saved = editor.update_in(cx, |editor, window, cx| editor.save(window, cx));
                    saved?.await
                }
                Ok(1) => true,
                _ => false,
            };
            if done {
                this.update_in(cx, |this, window, cx| this.remove(&document, window, cx))?;
            }
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn remove(&mut self, document: &Document, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.documents.iter().position(|other| other == document) else {
            return;
        };
        self.documents.remove(index);
        let last = self.documents.len().saturating_sub(1);
        let current = if index < self.current {
            self.current - 1
        } else {
            self.current.min(last)
        };
        self.show(current, None, window, cx);
    }

    pub fn bar(&self, is_shown: bool, cx: &mut Context<Self>) -> TabBar {
        let muted = cx.theme().muted_foreground;
        let tabs = self.documents.iter().enumerate().map(|(i, document)| {
            let path = document.path(cx);
            let name = path.file_name().unwrap_or_default();
            let mut others = self.documents.iter().filter(|other| *other != document);
            let ambiguous = others.any(|other| other.path(cx).file_name() == Some(name));
            let name = name.to_string_lossy();
            let label = match path.parent().and_then(Path::file_name) {
                Some(folder) if ambiguous => format!("{name} — {}", folder.to_string_lossy()),
                _ => name.into_owned(),
            };
            let dirty = document.is_dirty(cx);
            let document = document.clone();
            Tab::new().group("tab").label(label).suffix(
                h_flex()
                    .relative()
                    .size(px(20.0))
                    .justify_center()
                    .when(dirty, |slot| {
                        let dot = div().size(px(7.0)).rounded_full().bg(muted);
                        slot.child(dot.group_hover("tab", |dot| dot.invisible()))
                    })
                    .child(
                        Button::new(("close", i))
                            .icon(IconName::X)
                            .ghost()
                            .xsmall()
                            .absolute()
                            .when(dirty || !is_shown || self.current != i, |button| {
                                button.invisible()
                            })
                            .group_hover("tab", |button| button.visible())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close(document.clone(), window, cx);
                            })),
                    ),
            )
        });
        TabBar::new("files")
            .segmented()
            .w_full()
            .max_width(px(260.0))
            .track_scroll(&self.scroll)
            .when(is_shown, |bar| bar.selected_index(self.current))
            .on_click(cx.listener(|this, i, window, cx| {
                this.leave(cx);
                this.show(*i, None, window, cx);
            }))
            .children(tabs)
    }
}

impl Focusable for Tabs {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.current() {
            Some(document) => document.focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = v_flex().size_full().track_focus(&self.focus);
        let Some(document) = self.current() else {
            let hints: [(&dyn Action, &str); 3] = [
                (&GoToFile, "Go to file"),
                (&SearchFolder, "Search in folder"),
                (&ToggleSidebar, "Toggle sidebar"),
            ];
            let hints = hints.map(|(action, label)| {
                h_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .w(px(64.0))
                            .justify_end()
                            .children(Kbd::binding_for_action(action, None, window)),
                    )
                    .child(label.to_string())
            });
            return view.items_center().justify_center().child(
                v_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .children(hints),
            );
        };
        let note = document.note(cx).map(|note| {
            div()
                .absolute()
                .right_0()
                .bottom_0()
                .px_4()
                .py_1p5()
                .rounded(cx.theme().radius_lg)
                .bg(cx.theme().background)
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(note)
        });
        let editor = self.editor(cx).filter(|editor| editor.has_preview());
        let switch = editor.map(|editor| {
            let (icon, label) = match editor.is_source() {
                true => (IconName::Eye, "Preview"),
                false => (IconName::Pencil, "Edit"),
            };
            let switch = div().absolute().top_2().right_2();
            switch.child(tool("source", icon, label, &ToggleSource))
        });
        view.relative()
            .child(document.view())
            .children(note)
            .children(switch)
    }
}
