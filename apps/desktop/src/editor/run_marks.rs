use std::ops::Range;
use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{LineDecoration, LineDecorationProvider};
use runner::Target;

pub struct RunMarks(pub Rc<[Target]>);

impl LineDecorationProvider for RunMarks {
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let shown = self.0.iter().filter(|target| rows.contains(&target.line));
        let icon = |target: &Target| {
            LineDecoration::new(target.line)
                .with_gutter_icon(IconName::Play.path(), cx.theme().success)
        };
        shown.map(icon).collect()
    }

    fn has_gutter_icons(&self) -> bool {
        !self.0.is_empty()
    }
}
