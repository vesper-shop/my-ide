use std::path::{Path, PathBuf};

use gpui_kit::base::ScrollBounce;
use gpui_kit::component::text::{
    CaretAffinity, MarkdownExtensions, RenderedText, TextView, TextViewState, TextViewStyle,
};
use gpui_kit::*;
use percent_encoding::percent_decode_str;
use url::Url;

use super::{Jump, Place, anchors};

const COLUMN: Pixels = px(640.0);
const LINE: Pixels = px(28.0);
const MARGIN: Pixels = px(24.0);

pub struct Prose {
    file: PathBuf,
    source: String,
    text: Entity<TextViewState>,
    focus: FocusHandle,
    /// Where to go once a frame has shown where the text is.
    place: Option<Place>,
}

impl EventEmitter<Jump> for Prose {}

impl Prose {
    pub fn new(file: &Path, source: String, cx: &mut Context<Self>) -> Self {
        Self {
            file: file.into(),
            text: cx.new(|cx| TextViewState::markdown(&source, cx).hit_testable(true)),
            source,
            focus: cx.focus_handle(),
            place: None,
        }
    }

    pub fn set_source(&mut self, source: String, cx: &mut App) {
        self.text
            .update(cx, |state, cx| state.set_text(&source, cx));
        self.source = source;
    }

    pub fn show(&mut self, place: Place, cx: &mut Context<Self>) {
        self.place = Some(place);
        cx.notify();
    }

    pub fn top(&self, cx: &App) -> Option<usize> {
        if self.place.is_some() {
            return None;
        }
        let text = self.text.read(cx);
        let page = text.list_state().viewport_bounds();
        Some(text.source_offset_for_point(page.origin)?.offset())
    }

    pub fn position(&self, offset: usize, cx: &App) -> Option<Point<Pixels>> {
        let text = self.text.read(cx);
        let page = text.list_state().viewport_bounds();
        let line = text.bounds_for_source_offset(offset, CaretAffinity::Downstream)?;
        Some(line.center()).filter(|center| page.contains(center))
    }

    fn arrive(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).rendered_text();
        let start = match self.place.take() {
            Some(Place::Heading(name)) => anchors::position(&text, &name),
            Some(Place::Read(offset)) if self.position(offset, cx).is_none() => {
                Some(line(&text, offset))
            }
            _ => None,
        };
        if let Some(start) = start {
            self.text.update(cx, |text, cx| {
                // Text is revealed at the top of the page when it is above the page.
                text.list_state().scroll_to_end();
                text.reveal_range(start..start, cx)
                    .expect("the place is in this text");
            });
        }
    }

    fn scroll(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let list = self.text.read(cx).list_state();
        let page = list.viewport_bounds().size.height * 0.9;
        match event.keystroke.unparse(cx.platform_info().os).as_str() {
            "up" => list.scroll_by(-LINE),
            "down" => list.scroll_by(LINE),
            "pageup" | "shift-space" => list.scroll_by(-page),
            "pagedown" | "space" => list.scroll_by(page),
            "home" | "cmd-up" | "ctrl-home" => list.scroll_to(ListOffset::default()),
            "end" | "cmd-down" | "ctrl-end" => list.scroll_to_end(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn follow(&self, link: &str, cx: &mut Context<Self>) {
        let Some(url) = resolve(&self.file, link) else {
            return;
        };
        let Ok(path) = url.to_file_path() else {
            return cx.open_url(url.as_str());
        };
        let heading = url.fragment().map(|name| {
            let name = percent_decode_str(name).decode_utf8_lossy();
            Place::Heading(anchors::name(&name))
        });
        cx.emit(Jump {
            path,
            place: heading,
        });
    }
}

fn resolve(file: &Path, link: &str) -> Option<Url> {
    Url::from_file_path(file).ok()?.join(link).ok()
}

fn line(text: &RenderedText, offset: usize) -> usize {
    let source = text.source();
    // The place can be older than the text.
    let before = &source[..source.floor_char_boundary(offset)];
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    // The last lines can be ones that show nothing.
    let shown = text.range_for_source(start..source.len());
    shown.map_or(text.as_str().len(), |shown| shown.start)
}

impl Focusable for Prose {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Prose {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.text.read(cx);
        // Long text is parsed in the background.
        if self.place.is_some() && state.rendered_text().source() == self.source {
            cx.on_next_frame(window, |this, _, cx| this.arrive(cx));
        }
        let list = state.list_state().clone();
        let file = self.file.clone();
        let this = cx.weak_entity();
        let text = TextView::new(&self.text)
            .style(TextViewStyle::default().paragraph_gap(rems(1.0)))
            .scrollable(true)
            .selectable(true)
            .text_size(px(16.0))
            .line_height(LINE)
            .py(MARGIN)
            .markdown_extensions(MarkdownExtensions::default().frontmatter())
            .image_source(move |uri| {
                let file = resolve(&file, uri).and_then(|url| url.to_file_path().ok());
                file.map_or_else(|| uri.clone().into(), ImageSource::from)
            })
            .on_link_click(move |link, _, _, cx| {
                this.update(cx, |this, cx| this.follow(link, cx)).ok();
            });
        let page = canvas(
            move |bounds, window, cx| {
                // The margins are part of the view, which has its scroll bar at its own edge.
                let margin = ((bounds.size.width - COLUMN) / 2.0).max(MARGIN);
                let (blocks, top) = (list.item_count(), list.logical_scroll_top());
                // The view itself only scrolls over the text.
                let mut page = ScrollBounce::new("page", &list, text.px(margin))
                    .enabled(false)
                    .into_any_element();
                page.layout_as_root(bounds.size.into(), window, cx);
                // The view starts over when the number of blocks changes.
                if list.item_count() != blocks {
                    list.scroll_to(top);
                }
                page.prepaint_at(bounds.origin, window, cx);
                page
            },
            |_, mut page, window, cx| page.paint(window, cx),
        );
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::scroll))
            .child(page.size_full())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::resolve;

    #[test]
    fn links() {
        let root = if cfg!(windows) { "C:/" } else { "/" };
        let file = Path::new(root).join("docs/d.md");
        let url = |link| resolve(&file, link).unwrap().to_string();
        let local = |path| format!("file:///{}{path}", root.trim_start_matches('/'));
        assert_eq!(url("b%20c.md#part"), local("docs/b%20c.md#part"));
        assert_eq!(url("../README.md"), local("README.md"));
        assert_eq!(url("#part"), local("docs/d.md#part"));
        assert_eq!(url("https://example.com/"), "https://example.com/");
    }
}
