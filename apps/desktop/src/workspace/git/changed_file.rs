use git::Kind;
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::*;

use crate::theme::change_color;
use crate::workspace::file_icon::file_icon;

pub fn changed_file(path: &str, kind: Kind, cx: &App) -> Div {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let color = change_color(kind, cx);
    let note = match kind {
        Kind::Conflicted => format!("conflict  {folder}"),
        _ => folder.into(),
    };
    h_flex()
        .gap_2()
        .text_sm()
        .child(
            Icon::new(file_icon(name))
                .flex_none()
                .size_4()
                .text_color(color),
        )
        .child(div().flex_none().text_color(color).child(name.to_string()))
        .child(
            div()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(note),
        )
}
