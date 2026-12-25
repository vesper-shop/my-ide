use gpui_kit::component::command::{Command, CommandState};
use gpui_kit::component::{ActiveTheme, WindowExt, h_flex};
use gpui_kit::*;

pub fn show<V: Render + Focusable>(view: Entity<V>, window: &mut Window, cx: &mut App) {
    let focus = view.focus_handle(cx);
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .close_button(false)
            .w(px(640.0))
            .min_h_0()
            .p_0()
            .child(view.clone())
    });
    window.focus(&focus, cx);
}

pub fn list(state: &Entity<CommandState>, window: &Window, cx: &App) -> Command {
    // The dialog cuts off what does not fit in a small window.
    let height = px(420.0).min(window.viewport_size().height * 0.7);
    Command::new(state)
        .bordered(false)
        .rounded(cx.theme().radius_lg)
        .max_h(height)
}

pub fn row(name: SharedString, note: SharedString, cx: &App) -> Div {
    let note = div()
        .flex_1()
        .truncate()
        .text_right()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(note);
    let name = div()
        .flex_none()
        .max_w(relative(0.7))
        .truncate()
        .child(name);
    h_flex().w_full().gap_2().child(name).child(note)
}
