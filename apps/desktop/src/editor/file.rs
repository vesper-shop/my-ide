use std::path::Path;

use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use super::{Editor, Saved, picture};

pub enum Content {
    Text(String),
    Picture(Image),
    Unknown,
}

impl Content {
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let bytes = match String::from_utf8(bytes) {
            Ok(text) => return Ok(Self::Text(text)),
            Err(error) => error.into_bytes(),
        };
        Ok(match picture::format(&bytes) {
            Some(format) => Self::Picture(Image::from_bytes(format, bytes)),
            None => Self::Unknown,
        })
    }
}

impl Editor {
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_committed_outdated = true;
        let path = self.path.clone();
        let content = cx.background_spawn(async move { Content::read(&path) });
        cx.spawn_in(window, async move |this, cx| {
            // A file that is gone or no longer text keeps showing what was last read.
            let Ok(Content::Text(text)) = content.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                if this.is_dirty || this.saved == *text {
                    return;
                }
                this.state.update(cx, |state, cx| {
                    let (selection, scroll) = (state.selected_range(), state.scroll_offset());
                    state.replace_all(text, window, cx);
                    state.set_selected_range(selection, cx);
                    state.set_scroll_offset(scroll, cx);
                    this.saved = state.text().clone();
                });
            })
            .ok();
        })
        .detach();
    }

    /// Resolves to whether the file was written.
    pub fn save(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let is_saved =
            |bytes: Vec<u8>| std::str::from_utf8(&bytes).is_ok_and(|text| self.saved == *text);
        let conflict = std::fs::read(&self.path).is_ok_and(|bytes| !is_saved(bytes));
        let answer = conflict.then(|| {
            window.prompt(
                PromptLevel::Warning,
                &format!("“{}” changed on disk.", self.name),
                Some("Saving replaces those changes with yours."),
                &["Overwrite", "Cancel"],
                cx,
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Some(answer) = answer
                && answer.await != Ok(0)
            {
                return false;
            }
            this.update_in(cx, |this, window, cx| {
                let text = this.state.read(cx).text().clone();
                if let Err(error) = std::fs::write(&this.path, text.to_string()) {
                    let error = Notification::error(error.to_string());
                    window.push_notification(error.title("Could not save the file"), cx);
                    return false;
                }
                this.saved = text;
                this.is_dirty = false;
                cx.emit(Saved);
                cx.notify();
                true
            })
            .unwrap_or(false)
        })
    }
}
