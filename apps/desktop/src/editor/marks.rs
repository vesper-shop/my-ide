use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{
    GutterDecoration, RangeDecoration, RangeDecorationStyle, RopeExt as _,
};
use gpui_kit::*;

use super::{Editor, SOURCE_SIZE, names};
use crate::theme;

// The caret passes many names on its way.
const PAUSE: Duration = Duration::from_millis(100);

impl Editor {
    pub(super) fn find_uses(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text().clone();
        if text.len() > SOURCE_SIZE {
            return;
        }
        let (path, caret) = (self.path.clone(), self.caret);
        self.finding_uses = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let uses = cx.background_spawn(async move { names::repeated(&path, &text, caret) });
            let uses = uses.await;
            this.update(cx, |this, cx| {
                // Setting them draws the window.
                if uses.is_empty() && this.uses.get_ranges(cx).is_empty() {
                    return;
                }
                let color = cx.theme().selection;
                let uses = uses.into_iter().map(|range| {
                    RangeDecoration::new(range)
                        .with_style(RangeDecorationStyle::Fill)
                        .with_color(color)
                });
                this.uses.set(uses.collect(), cx);
            })
            .ok();
        });
    }

    pub(super) fn find_changes(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text().clone();
        let Some(committed) = self.committed.clone() else {
            return self.changes.clear(cx);
        };
        if text.len() > SOURCE_SIZE {
            return;
        }
        self.finding_changes = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let changes = cx.background_spawn(async move {
                let changes = git::line_changes(&committed, &text.to_string()).into_iter();
                let changes = changes.map(|change| {
                    let start = text.line_start_offset(change.lines.start);
                    let end = text.line_start_offset(change.lines.end);
                    (change.kind, start..end)
                });
                changes.collect::<Vec<_>>()
            });
            let changes = changes.await;
            this.update(cx, |this, cx| {
                let marks = changes.into_iter().map(|(kind, range)| {
                    GutterDecoration::new(range).with_color(theme::change_color(kind, cx))
                });
                let marks = marks.collect();
                this.changes.set(marks, cx);
            })
            .ok();
        });
    }

    /// Starts Git, so only the file in front does this.
    pub fn read_committed(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.is_committed_outdated) {
            return;
        }
        let path = self.path.clone();
        let committed = cx.background_spawn(async move {
            let repository = git::Repository::containing(&path)?;
            repository.committed(&path).map(Arc::from)
        });
        self.reading_committed = cx.spawn(async move |this, cx| {
            let committed = committed.await;
            this.update(cx, |this, cx| {
                if this.committed != committed {
                    this.committed = committed;
                    this.find_changes(cx);
                }
            })
            .ok();
        });
    }
}
