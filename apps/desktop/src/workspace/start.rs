use std::io;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::recent::{location, name};
use crate::actions::Open;
use crate::assets::LOGO;

pub struct Chosen(pub PathBuf);

pub struct Start {
    recent: io::Result<Vec<PathBuf>>,
}

impl EventEmitter<Chosen> for Start {}

impl Start {
    pub fn new(recent: io::Result<Vec<PathBuf>>) -> Self {
        Self { recent }
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let list = v_flex().w_full().gap_0p5();
        let list = match &self.recent {
            Err(error) => list
                .text_sm()
                .child(format!("Could not read the recent folders: {error}")),
            Ok(folders) => list.children(folders.iter().enumerate().map(|(i, folder)| {
                let name = name(folder);
                let chosen = folder.clone();
                Button::new(("recent", i))
                    .ghost()
                    .w_full()
                    .accessibility_label(name.clone())
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Chosen(chosen.clone()))))
                    .child(
                        h_flex()
                            .w_full()
                            .gap_4()
                            .justify_between()
                            .child(
                                div()
                                    .flex_none()
                                    .max_w(relative(0.7))
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(location(folder)),
                            ),
                    )
            })),
        };
        let page = v_flex()
            .min_h_full()
            .items_center()
            .justify_center()
            .pb(px(72.0))
            .child(
                v_flex()
                    .w(px(420.0))
                    .items_center()
                    .gap_6()
                    .child(img(LOGO).size(px(72.0)))
                    .child(list)
                    .child(
                        Button::new("open")
                            .label("Open…")
                            .outline()
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(Open), cx)),
                    ),
            );
        div()
            .id("start")
            .size_full()
            .overflow_y_scroll()
            .child(page)
    }
}
