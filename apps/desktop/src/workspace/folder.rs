mod branches;
mod commits;
mod git;
mod history;
mod navigation;
mod running;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme, Sizable, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use runner::Target;
use symbols::Reference;

use super::git::{Changes, History, Patch};
use super::output::Output;
use super::tabs::{Shown, Tabs};
use super::tree::FileTree;
use super::{menu, recent, title_bar, tool};
use crate::actions::{
    CloseTab, GoToFile, GoToLine, Reveal, SwitchProject, ToggleOutput, ToggleSidebar,
};
use crate::editor::{Followed, Jump, Saved};

pub struct Folder {
    root: PathBuf,
    tree: Entity<FileTree>,
    pub(super) tabs: Entity<Tabs>,
    pub(super) output: Entity<Output>,
    pub(super) changes: Option<Entity<Changes>>,
    page: Page,
    lookup: Task<()>,
    project_targets: Vec<Target>,
    target: Option<Target>,
    sidebar_shown: bool,
    output_shown: bool,
}

enum Page {
    Files,
    Changes(Entity<Changes>),
    History(Entity<History>),
}

impl Folder {
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| FileTree::new(root.clone(), cx));
        let tabs = cx.new(Tabs::new);
        tabs.update(cx, |tabs, cx| tabs.follow(&tree, window, cx));
        cx.subscribe_in(&tabs, window, |this, _, Shown(path), window, cx| {
            this.show_page(Page::Files, window, cx);
            this.tree.update(cx, |tree, cx| tree.reveal(path, cx));
        })
        .detach();
        cx.subscribe(&tabs, |this, _, _: &Saved, cx| {
            this.read_targets(cx);
            this.reload_git(cx);
        })
        .detach();
        cx.subscribe_in(&tabs, window, |this, _, target: &Target, window, cx| {
            this.run(target.clone(), window, cx)
        })
        .detach();
        cx.subscribe_in(&tabs, window, |this, _, Followed(name), window, cx| {
            let editor = this.tabs.read(cx).editor(cx);
            let text = editor.map(|editor| editor.state().read(cx).text());
            if let Some(offset) = text.map(|text| text.position_to_offset(name)) {
                this.look_up(offset, Reference::declarations, window, cx);
            }
        })
        .detach();
        let output = cx.new(|cx| Output::new(window, cx));
        // The title bar shows the tabs, and whether something runs.
        cx.observe(&tabs, |_, _, cx| cx.notify()).detach();
        cx.observe(&output, |_, _, cx| cx.notify()).detach();
        let mut folder = Self {
            root,
            tree,
            tabs,
            output,
            changes: None,
            page: Page::Files,
            lookup: Task::ready(()),
            project_targets: Vec::new(),
            target: None,
            sidebar_shown: true,
            output_shown: false,
        };
        folder.find_repository(window, cx);
        folder.read_targets(cx);
        folder
    }

    fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(changes) = &self.changes {
            let is_open = matches!(page, Page::Changes(_));
            changes.update(cx, |changes, cx| changes.set_open(is_open, cx));
        }
        self.page = page;
        window.focus(&self.focus_handle(cx), cx);
        cx.notify();
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn unsaved(&self, cx: &App) -> usize {
        self.tabs.read(cx).unsaved(cx)
    }

    pub fn open(&self, path: PathBuf, window: &mut Window, cx: &mut App) {
        let jump = Jump { path, place: None };
        self.tabs.update(cx, |tabs, cx| tabs.open(jump, window, cx));
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.update(cx, FileTree::reload);
        self.tabs.update(cx, |tabs, cx| tabs.reload(window, cx));
        self.read_targets(cx);
        match &self.changes {
            Some(_) => self.reload_git(cx),
            None => self.find_repository(window, cx),
        }
    }

    fn after_save(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let saved = self.tabs.update(cx, |tabs, cx| tabs.save_all(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            if saved.await {
                this.update_in(cx, then).ok();
            }
        })
        .detach();
    }

    fn confirm(
        &self,
        question: &str,
        detail: &str,
        answer: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let answers = [answer, "Cancel"];
        let answer = window.prompt(PromptLevel::Warning, question, Some(detail), &answers, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, then).ok();
            }
        })
        .detach();
    }

    fn close(&mut self, close: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::Files if self.tabs.read(cx).path(cx).is_none() => cx.propagate(),
            Page::Files => self
                .tabs
                .update(cx, |tabs, cx| tabs.close_current(close, window, cx)),
            Page::Changes(_) | Page::History(_) => self.show_page(Page::Files, window, cx),
        }
    }

    pub(super) fn patch<'a>(&self, cx: &'a App) -> Option<&'a Entity<Patch>> {
        match &self.page {
            Page::Files => None,
            Page::Changes(changes) => Some(changes.read(cx).patch()),
            Page::History(history) => Some(history.read(cx).patch()),
        }
    }

    fn render_sidebar(&self, cx: &App) -> impl IntoElement {
        let list: AnyView = match &self.page {
            Page::Files => self.tree.clone().into(),
            Page::Changes(changes) => changes.clone().into(),
            Page::History(history) => history.clone().into(),
        };
        let project = Button::new("project")
            .label(recent::name(&self.root))
            .ghost()
            .small()
            .max_w_full()
            .dropdown_caret(true)
            .tooltip_with_action("Switch project", &SwitchProject, None)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(SwitchProject), cx));
        let search = tool("search", IconName::Search, "Go to file", &GoToFile);
        let tools = h_flex().flex_none().pr_2().gap_1();
        v_flex()
            .id("sidebar")
            .size_full()
            .child(
                title_bar()
                    .window_controls(false)
                    .children(menu())
                    // The bar grows with what is in it, so the name has to start from nothing.
                    .child(h_flex().flex_1().w_0().child(project))
                    .child(tools.child(search).child(sidebar_toggle())),
            )
            .child(div().flex_1().min_h_0().child(list))
            .children(self.render_git_bar(cx))
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> TitleBar {
        let is_shown = matches!(self.page, Page::Files);
        let tabs = self.tabs.update(cx, |tabs, cx| tabs.bar(is_shown, cx));
        title_bar()
            .map(|bar| match self.sidebar_shown {
                true => bar.pl_2(),
                false => bar.children(menu()).child(sidebar_toggle()),
            })
            .child(h_flex().flex_1().w_0().h_full().child(tabs))
            .child(self.render_run(cx))
    }

    fn render_cards(&self, cx: &App) -> AnyElement {
        let (color, radius) = (cx.theme().background, cx.theme().radius_lg);
        let card = |view: AnyView| {
            let card = div().size_full().overflow_hidden();
            card.rounded(radius).bg(color).child(view)
        };
        let page = card(match self.patch(cx) {
            Some(patch) => patch.clone().into(),
            None => self.tabs.clone().into(),
        });
        if !self.output_shown {
            return page.into_any_element();
        }
        v_resizable("cards")
            .with_handle_appearance(Rc::new(|_, _, _| Some(Empty.into_any_element())))
            .child(resizable_panel().child(page))
            .child(
                resizable_panel()
                    .size(px(220.0))
                    .size_range(px(96.0)..px(640.0))
                    .fixed()
                    .pt_2()
                    .child(card(self.output.clone().into())),
            )
            .into_any_element()
    }
}

fn sidebar_toggle() -> impl IntoElement {
    let icon = IconName::PanelLeft;
    tool("sidebar", icon, "Toggle sidebar", &ToggleSidebar)
}

impl Focusable for Folder {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.page {
            Page::Files => self.tabs.focus_handle(cx),
            Page::Changes(changes) => changes.focus_handle(cx),
            Page::History(history) => history.focus_handle(cx),
        }
    }
}

impl Render for Folder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = v_flex()
            .id("main")
            .size_full()
            .child(self.render_title_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pr_2()
                    .pb_2()
                    .when(!self.sidebar_shown, |main| main.pl_2())
                    .child(self.render_cards(cx)),
            );
        let panels = h_resizable("panels")
            // What is dragged is the gap between the cards.
            .with_handle_appearance(Rc::new(|_, _, _| Some(Empty.into_any_element())))
            .child(
                resizable_panel()
                    .visible(self.sidebar_shown)
                    .size(px(260.0))
                    .size_range(px(160.0)..px(560.0))
                    .fixed()
                    .child(self.render_sidebar(cx)),
            )
            .child(resizable_panel().child(main));
        div()
            .size_full()
            // A click beside the page would otherwise leave the keys without a target.
            .track_focus(&self.focus_handle(cx))
            .on_action(window.listener_for(&self.tabs, Tabs::save))
            .on_action(window.listener_for(&self.tabs, Tabs::toggle_source))
            .on_action(cx.listener(Self::close))
            .on_action(cx.listener(|this, _: &Reveal, _, cx| {
                cx.reveal_path(this.tabs.read(cx).path(cx).unwrap_or(&this.root))
            }))
            .on_action(window.listener_for(&self.tabs, Tabs::next))
            .on_action(window.listener_for(&self.tabs, Tabs::previous))
            .on_action(window.listener_for(&self.tabs, Tabs::go_back))
            .on_action(window.listener_for(&self.tabs, Tabs::go_forward))
            .on_action(window.listener_for(&self.output, Output::stop))
            .on_action(cx.listener(|this, _: &GoToFile, window, cx| this.find_file("", window, cx)))
            .on_action(
                cx.listener(|this, _: &GoToLine, window, cx| this.find_file(":", window, cx)),
            )
            .on_action(cx.listener(Self::find_text))
            .on_action(cx.listener(Self::find_usages))
            .on_action(cx.listener(Self::show_structure))
            .on_action(cx.listener(Self::find_target))
            .on_action(cx.listener(Self::run_target))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.sidebar_shown = !this.sidebar_shown;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleOutput, _, cx| {
                this.output_shown = !this.output_shown;
                cx.notify();
            }))
            .map(|view| self.git_actions(view, window, cx))
            .child(panels)
    }
}
