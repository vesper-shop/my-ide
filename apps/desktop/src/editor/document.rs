use std::path::{Path, PathBuf};

use gpui_kit::*;

use super::{Content, Editor, Picture};

/// What a tab shows.
#[derive(Clone, PartialEq)]
pub enum Document {
    Text(Entity<Editor>),
    Picture(PathBuf, Entity<Picture>),
}

impl Document {
    pub fn editor(&self) -> Option<&Entity<Editor>> {
        match self {
            Self::Text(editor) => Some(editor),
            Self::Picture(..) => None,
        }
    }

    pub fn path<'a>(&'a self, cx: &'a App) -> &'a Path {
        match self {
            Self::Text(editor) => editor.read(cx).path(),
            Self::Picture(path, _) => path,
        }
    }

    pub fn is_dirty(&self, cx: &App) -> bool {
        self.editor()
            .is_some_and(|editor| editor.read(cx).is_dirty())
    }

    pub fn view(&self) -> AnyView {
        match self {
            Self::Text(editor) => editor.clone().into(),
            Self::Picture(_, picture) => picture.clone().into(),
        }
    }

    pub fn reload(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Text(editor) => editor.update(cx, |editor, cx| editor.reload(window, cx)),
            Self::Picture(path, picture) => {
                let path = path.clone();
                let content = cx.background_spawn(async move { Content::read(&path) });
                picture.update(cx, |_, cx| {
                    cx.spawn(async move |this, cx| {
                        if let Ok(Content::Picture(image)) = content.await {
                            this.update(cx, |this, cx| this.set_source(image, cx)).ok();
                        }
                    })
                    .detach();
                });
            }
        }
    }

    /// Where the caret is in text, and how large a picture is.
    pub fn note(&self, cx: &App) -> Option<String> {
        let picture = match self {
            Self::Text(editor) => {
                let editor = editor.read(cx);
                if editor.is_source() {
                    let caret = editor.state().read(cx).cursor_position();
                    return Some(format!("{}:{}", caret.line + 1, caret.character + 1));
                }
                editor.picture()?
            }
            Self::Picture(_, picture) => picture,
        };
        let size = picture.read(cx).size()?;
        Some(format!("{} × {}", size.width, size.height))
    }
}

impl Focusable for Document {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Text(editor) => editor.focus_handle(cx),
            Self::Picture(_, picture) => picture.focus_handle(cx),
        }
    }
}
