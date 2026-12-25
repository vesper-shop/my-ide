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
use crate::editor::{Editor, File, Followed, Jump, Place, Saved};

pub struct Shown(pub PathBuf);

pub struct Tabs {
    editors: Vec<Entity<Editor>>,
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
            editors: Vec::new(),
            current: 0,
            back: Vec::new(),
            forward: Vec::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn current<'a>(&self, cx: &'a App) -> Option<&'a Editor> {
        let editor = self.editors.get(self.current)?;
        Some(editor.read(cx))
    }

    pub fn unsaved(&self, cx: &App) -> usize {
        let editors = self.editors.iter();
        editors.filter(|editor| editor.read(cx).is_dirty()).count()
    }

    pub fn reload(&self, window: &mut Window, cx: &mut App) {
        for editor in &self.editors {
            editor.update(cx, |editor, cx| editor.reload(window, cx));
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
        let mut editors = self.editors.iter();
        editors.position(|editor| editor.read(cx).path() == path)
    }

    pub fn open(&mut self, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        self.load(jump, window, cx);
    }

    fn here(&self, cx: &App) -> Option<Jump> {
        let editor = self.current(cx)?;
        let caret = editor.state().read(cx).selected_range().end;
        Some(Jump {
            path: editor.path().into(),
            place: editor.is_source().then_some(Place::Bytes(caret..caret)),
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
        let file = cx.background_spawn({
            let path = path.clone();
            async move { File::read(path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let file = file.await;
            this.update_in(cx, |this, window, cx| {
                // Another request for the same file can have been faster.
                if let Some(index) = this.position(&path, cx) {
                    return this.show(index, place, window, cx);
                }
                match file {
                    Ok(file) => {
                        let editor = cx.new(|cx| Editor::new(file, window, cx));
                        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
                        cx.subscribe(&editor, |_, _, target: &Target, cx| cx.emit(target.clone()))
                            .detach();
                        cx.subscribe(&editor, |_, _, name: &Followed, cx| cx.emit(name.clone()))
                            .detach();
                        cx.subscribe(&editor, |_, _, _: &Saved, cx| cx.emit(Saved))
                            .detach();
                        this.follow(&editor, window, cx);
                        this.editors.push(editor);
                        this.show(this.editors.len() - 1, place, window, cx);
                    }
                    Err(error) => {
                        let error = Notification::error(error);
                        let title = format!("Could not open {}", path.display());
                        window.push_notification(error.title(title), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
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
        let Some(editor) = self.editors.get(index) else {
            return window.focus(&self.focus, cx);
        };
        self.scroll.scroll_to_item(index);
        if let Some(place) = place {
            editor.update(cx, |editor, cx| editor.select(place, window, cx));
        }
        window.focus(&editor.focus_handle(cx), cx);
        cx.emit(Shown(editor.read(cx).path().to_path_buf()));
    }

    pub fn save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editors.get(self.current) {
            let saved = editor.update(cx, |editor, cx| editor.save(window, cx));
            saved.detach();
        }
    }

    pub fn toggle_source(&mut self, _: &ToggleSource, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editors.get(self.current) {
            editor.update(cx, |editor, cx| editor.toggle_source(window, cx));
        }
    }

    /// Resolves to whether every changed file was written.
    pub fn save_all(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let editors = self.editors.iter();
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
        if !self.editors.is_empty() {
            self.leave(cx);
            self.show((self.current + 1) % self.editors.len(), None, window, cx);
        }
    }

    pub fn previous(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.editors.len();
        if count > 0 {
            self.leave(cx);
            self.show((self.current + count - 1) % count, None, window, cx);
        }
    }

    pub fn close_current(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        match self.editors.get(self.current) {
            Some(editor) => self.close(editor.clone(), window, cx),
            None => window.remove_window(),
        }
    }

    fn close(&mut self, editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        if !editor.read(cx).is_dirty() {
            return self.remove(&editor, window, cx);
        }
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
                this.update_in(cx, |this, window, cx| this.remove(&editor, window, cx))?;
            }
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn remove(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.editors.iter().position(|other| other == editor) else {
            return;
        };
        self.editors.remove(index);
        let last = self.editors.len().saturating_sub(1);
        let current = if index < self.current {
            self.current - 1
        } else {
            self.current.min(last)
        };
        self.show(current, None, window, cx);
    }

    pub fn bar(&self, is_shown: bool, cx: &mut Context<Self>) -> TabBar {
        let muted = cx.theme().muted_foreground;
        let tabs = self.editors.iter().enumerate().map(|(i, entity)| {
            let editor = entity.read(cx);
            let name = editor.name();
            let mut others = self.editors.iter().filter(|other| *other != entity);
            let ambiguous = others.any(|other| other.read(cx).name() == name);
            let label = match editor.path().parent().and_then(Path::file_name) {
                Some(folder) if ambiguous => {
                    format!("{name} — {}", folder.to_string_lossy()).into()
                }
                _ => name,
            };
            let dirty = editor.is_dirty();
            let entity = entity.clone();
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
                                this.close(entity.clone(), window, cx);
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
        match self.editors.get(self.current) {
            Some(editor) => editor.focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = v_flex().size_full().track_focus(&self.focus);
        let Some(editor) = self.editors.get(self.current) else {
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
        let shown = editor.read(cx);
        let position = shown.is_source().then(|| {
            let caret = shown.state().read(cx).cursor_position();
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
                .child(format!("{}:{}", caret.line + 1, caret.character + 1))
        });
        let switch = shown.is_markdown().then(|| {
            let (icon, label) = match shown.is_source() {
                true => (IconName::BookOpen, "Read"),
                false => (IconName::Pencil, "Edit"),
            };
            let switch = div().absolute().top_2().right_2();
            switch.child(tool("source", icon, label, &ToggleSource))
        });
        view.relative()
            .child(editor.clone())
            .children(position)
            .children(switch)
    }
}
