use std::path::{Path, PathBuf};

use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::*;
use url::Url;

use super::Jump;

pub struct Prose {
    folder: PathBuf,
    text: Entity<TextViewState>,
    focus: FocusHandle,
}

impl EventEmitter<Jump> for Prose {}

impl Prose {
    pub fn new(file: &Path, text: &str, cx: &mut Context<Self>) -> Self {
        Self {
            folder: file.parent().unwrap_or(file).into(),
            text: cx.new(|cx| TextViewState::markdown(text, cx).scrollable(true)),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_text(&self, text: &str, cx: &mut App) {
        self.text.update(cx, |state, cx| state.set_text(text, cx));
    }
}

fn resolve(folder: &Path, link: &str) -> Option<Url> {
    Url::from_directory_path(folder).ok()?.join(link).ok()
}

impl Focusable for Prose {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Prose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        let (links, images) = (self.folder.clone(), self.folder.clone());
        let text = TextView::new(&self.text)
            .style(TextViewStyle::default().paragraph_gap(rems(1.0)))
            .selectable(true)
            .text_size(px(16.0))
            .line_height(relative(1.75))
            .py(px(32.0))
            .image_source(move |uri| {
                let file = resolve(&images, uri).and_then(|url| url.to_file_path().ok());
                file.map_or_else(|| uri.clone().into(), ImageSource::from)
            })
            .on_link_click(move |link, _, _, cx| {
                // A link to a heading of the same file.
                if link.starts_with('#') {
                    return;
                }
                let Some(url) = resolve(&links, link) else {
                    return;
                };
                match url.to_file_path() {
                    Ok(path) => {
                        let jump = Jump { path, place: None };
                        this.update(cx, |_, cx| cx.emit(jump)).ok();
                    }
                    Err(()) => cx.open_url(url.as_str()),
                }
            });
        div()
            .size_full()
            .track_focus(&self.focus)
            .child(div().size_full().max_w(px(640.0)).mx_auto().child(text))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::resolve;

    #[test]
    fn links() {
        let url = |link| resolve(Path::new("/a/docs"), link).unwrap().to_string();
        assert_eq!(url("b%20c.md#part"), "file:///a/docs/b%20c.md#part");
        assert_eq!(url("../README.md"), "file:///a/README.md");
        assert_eq!(url("https://example.com/"), "https://example.com/");
    }
}
