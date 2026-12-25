use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme, WindowExt, h_flex};
use gpui_kit::*;

use super::show_dialog;

pub struct Choice<T> {
    pub name: SharedString,
    pub note: SharedString,
    pub value: T,
}

struct Choices<T> {
    title: &'static str,
    choices: Vec<Choice<T>>,
    typed: Option<fn(&str) -> Choice<T>>,
    state: Entity<CommandState>,
}

struct Chosen<T>(T);

impl<T: 'static> EventEmitter<Chosen<T>> for Choices<T> {}

/// Asks in a dialog. What is typed can be a choice as well.
pub fn choose<V: 'static, T: Clone + 'static>(
    title: &'static str,
    choices: Vec<Choice<T>>,
    typed: Option<fn(&str) -> Choice<T>>,
    chosen: fn(&mut V, T, &mut Window, &mut Context<V>),
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let list = cx.new(|cx| Choices {
        title,
        choices,
        typed,
        state: cx.new(|cx| CommandState::new(window, cx)),
    });
    cx.subscribe_in(&list, window, move |this, _, Chosen(value), window, cx| {
        window.close_all_dialogs(cx);
        chosen(this, value.clone(), window, cx);
    })
    .detach();
    show_dialog(list, window, cx);
}

impl<T: Clone + 'static> Choices<T> {
    fn typed(&self, cx: &App) -> Option<Choice<T>> {
        let query = self.state.read(cx).query(cx);
        let query = query.trim();
        let is_known = self.choices.iter().any(|choice| choice.name == query);
        let typed = self.typed.filter(|_| !query.is_empty() && !is_known)?;
        Some(typed(query))
    }
}

impl<T: 'static> Focusable for Choices<T> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl<T: Clone + 'static> Render for Choices<T> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let typed = self.typed(cx);
        let items = self.choices.iter().chain(&typed).map(|choice| {
            let (name, note) = (choice.name.clone(), choice.note.clone());
            let item = CommandItem::new()
                .label(name.clone())
                .keywords([note.clone()]);
            item.child(move |_, cx| {
                let note = div()
                    .flex_1()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(note.clone());
                h_flex().w_full().gap_2().child(name.clone()).child(note)
            })
        });
        let confirm = window.listener_for(&cx.entity(), |this, row: &usize, _, cx| {
            let typed = this.typed(cx);
            if let Some(choice) = this.choices.get(*row).or(typed.as_ref()) {
                cx.emit(Chosen(choice.value.clone()));
            }
        });
        Command::new(&self.state)
            .placeholder(self.title)
            .bordered(false)
            .rounded(cx.theme().radius_lg)
            .max_h(px(420.0))
            .items(items)
            .on_query(cx.listener(|_, _: &str, _, cx| cx.notify()))
            .on_confirm(move |index, window, cx| confirm(&index.row, window, cx))
    }
}
