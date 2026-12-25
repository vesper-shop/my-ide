use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Sizable, h_flex};
use gpui_kit::*;
use runner::Target;

use super::Folder;
use crate::actions::{Run, RunTarget, Stop};
use crate::editor::Editor;
use crate::workspace::choices::{Choice, choose};
use crate::workspace::tool;

impl Folder {
    fn targets(&self, cx: &App) -> Vec<Target> {
        let current = self.tabs.read(cx).editor(cx);
        let mut targets = current.map_or_else(Vec::new, |editor| editor.targets().to_vec());
        let others = self.project_targets.iter();
        let others = others.filter(|target| current.is_none_or(|it| it.path() != target.file));
        targets.extend(others.cloned());
        targets
    }

    fn target(&self, cx: &App) -> Option<Target> {
        let target = self.target.as_ref().or(self.project_targets.first());
        target
            .cloned()
            .or_else(|| self.targets(cx).into_iter().next())
    }

    pub(super) fn read_targets(&mut self, cx: &mut Context<Self>) {
        self.project_targets = runner::project_targets(&self.root);
        cx.notify();
    }

    fn set_target(&mut self, target: Target, cx: &mut Context<Self>) {
        self.target = Some(target);
        cx.notify();
    }

    pub(super) fn find_target(
        &mut self,
        _: &RunTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets = self.targets(cx).into_iter().map(|target| Choice {
            name: target.name.clone().into(),
            note: target.command.join(" ").into(),
            is_current: false,
            value: target,
        });
        choose("Run", targets.collect(), None, Self::run, window, cx);
    }

    pub(super) fn run_target(&mut self, _: &Run, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(target) => self.run(target, window, cx),
            None => self.find_target(&RunTarget, window, cx),
        }
    }

    pub(super) fn run(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        self.after_save(window, cx, |this, window, cx| {
            this.set_target(target.clone(), cx);
            this.output_shown = true;
            this.output
                .update(cx, |output, cx| output.start(target, window, cx));
        });
    }

    fn target_menu(
        &self,
        mut menu: PopupMenu,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> PopupMenu {
        let current = self.tabs.read(cx).editor(cx).map(Editor::path);
        let selected = self.target(cx);
        let is_selected = |target: &Target| {
            let selected = selected.as_ref();
            selected.is_some_and(|it| it.file == target.file && it.name == target.name)
        };
        for targets in self.targets(cx).chunk_by(|a, b| a.file == b.file) {
            let file = &targets[0].file;
            let title = match file.strip_prefix(&self.root) {
                Ok(name) if current != Some(file.as_path()) => name.display().to_string(),
                _ => "Current file".into(),
            };
            menu = menu.separator().label(title);
            for target in targets {
                let item = PopupMenuItem::new(target.name.clone()).checked(is_selected(target));
                let target = target.clone();
                menu = menu.item(item.on_click(
                    window.listener_for(&cx.entity(), move |this, _, _, cx| {
                        this.set_target(target.clone(), cx)
                    }),
                ));
            }
        }
        menu.scrollable(true)
    }

    pub(super) fn render_run(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        let target = self.target(cx).map(|target| {
            Button::new("target")
                .label(target.name)
                .ghost()
                .small()
                .max_w(px(200.0))
                .dropdown_caret(true)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                    this.update(cx, |this, cx| this.target_menu(menu, window, cx))
                })
        });
        let run = if self.output.read(cx).is_running() {
            tool("stop", IconName::Square, "Stop", &Stop)
        } else {
            tool("run", IconName::Play, "Run", &Run)
        };
        h_flex()
            .flex_none()
            .px_2()
            .gap_1()
            .children(target)
            .child(run)
    }
}
