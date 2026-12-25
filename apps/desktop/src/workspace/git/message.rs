use git::{Commit, Kind};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::diff::DiffFile;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::text::{MarkdownExtensions, TextView, TextViewStyle};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::changes::file_count;
use crate::theme::change_color;

pub fn render_message(
    commit: &Commit,
    files: &[DiffFile],
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let body = (!commit.body.is_empty()).then(|| {
        div()
            .id("body")
            .max_h(window.viewport_size().height * 0.4)
            .text_sm()
            .child(text("text", markdown(&commit.body)))
            .overflow_y_scrollbar()
    });
    v_flex()
        .id(SharedString::from(&commit.id))
        .flex_none()
        .gap_2()
        .px_4()
        .pt_1()
        .pb_4()
        .child(
            text("title", format!("# {}", commit.subject))
                .style(TextViewStyle::default().heading_font_size(|_, _| px(17.0))),
        )
        .child(render_details(commit, files, cx))
        .children(body)
}

fn render_details(commit: &Commit, files: &[DiffFile], cx: &App) -> Div {
    let date = SharedString::from(&commit.date);
    let refs = commit.refs.split(", ").filter(|name| !name.is_empty());
    let refs = refs.map(|name| {
        let name = name.trim_start_matches("HEAD -> ");
        let name = name.trim_start_matches("tag: ");
        Tag::secondary().small().child(name.to_string())
    });
    let additions: usize = files.iter().map(DiffFile::additions).sum();
    let deletions: usize = files.iter().map(DiffFile::deletions).sum();
    let lines = |count, kind| div().text_color(change_color(kind, cx)).child(count);
    let count = h_flex()
        .ml_auto()
        .gap_2()
        .child(file_count(files.len()))
        .child(lines(format!("+{additions}"), Kind::Added))
        .child(lines(format!("−{deletions}"), Kind::Deleted));
    h_flex()
        .flex_wrap()
        .gap_2()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .id("author")
                .child(format!("{}, {}", commit.author, commit.age))
                .tooltip(move |window, cx| Tooltip::new(date.clone()).build(window, cx)),
        )
        .child(
            Clipboard::new("id")
                .label(commit.id[..8].to_string())
                .value(&commit.id)
                .tooltip("Copy commit ID"),
        )
        .children(refs)
        .child(count)
}

fn text(id: &'static str, source: String) -> TextView {
    // `Vec<T>` is not HTML here.
    TextView::markdown(id, source)
        .markdown_extensions(MarkdownExtensions::default().raw_html(false))
        .selectable(true)
}

/// Keeps lines such as `Co-authored-by: …` at the end apart.
fn markdown(body: &str) -> String {
    let (text, last) = body.split_at(body.rfind("\n\n").map_or(0, |end| end + 2));
    let is_trailer = |line: &str| {
        let key = line.split_once(": ").map(|(key, _)| key);
        key.is_some_and(|key| !key.contains(' '))
    };
    if last.lines().all(is_trailer) {
        format!("{text}{}", last.replace('\n', "\\\n"))
    } else {
        body.into()
    }
}

#[cfg(test)]
mod tests {
    use super::markdown;

    #[test]
    fn trailers() {
        let text = "Why it\nwas made.";
        assert_eq!(markdown(text), text);
        let trailers = "Fixes: #1\nCo-authored-by: Someone <a@example.com>";
        let kept = "Fixes: #1\\\nCo-authored-by: Someone <a@example.com>";
        let body = format!("{text}\n\n{trailers}");
        assert_eq!(markdown(&body), format!("{text}\n\n{kept}"));
    }
}
