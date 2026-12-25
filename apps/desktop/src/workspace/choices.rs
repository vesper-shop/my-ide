use gpui_kit::assets::IconName;
use gpui_kit::component::command::{CommandItem, CommandState};
use gpui_kit::component::{Icon, WindowExt, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dialog;

pub struct Choice<T> {
    pub name: SharedString,
    pub note: SharedString,
    /// Has a check, and choosing it changes nothing.
    pub is_current: bool,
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
    dialog::show(list, window, cx);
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
        let has_current = self.choices.iter().any(|choice| choice.is_current);
        let items = self.choices.iter().chain(&typed).map(|choice| {
            let (name, note) = (choice.name.clone(), choice.note.clone());
            let is_current = choice.is_current;
            let item = CommandItem::new()
                .label(name.clone())
                .keywords([note.clone()]);
            item.child(move |_, cx| {
                let check = is_current.then(|| Icon::new(IconName::Check).size_4());
                h_flex()
                    .w_full()
                    .gap_2()
                    .when(has_current, |row| {
                        row.child(div().flex_none().size_4().children(check))
                    })
                    .child(dialog::row(name.clone(), note.clone(), cx).min_w_0())
            })
        });
        let confirm = window.listener_for(&cx.entity(), |this, row: &usize, window, cx| {
            let typed = this.typed(cx);
            match this.choices.get(*row).or(typed.as_ref()) {
                Some(choice) if choice.is_current => window.close_all_dialogs(cx),
                Some(choice) => cx.emit(Chosen(choice.value.clone())),
                None => {}
            }
        });
        dialog::list(&self.state, window, cx)
            .placeholder(self.title)
            .items(items)
            .on_query(cx.listener(|_, _: &str, _, cx| cx.notify()))
            .on_confirm(move |index, window, cx| confirm(&index.row, window, cx))
    }
}
