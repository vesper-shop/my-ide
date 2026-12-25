use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{
    GutterColumn, InputHitArea, LineDecoration, LineDecorationProvider,
};
use gpui_kit::{App, Pixels, Point};
use runner::Target;

use super::{Editor, SOURCE_SIZE};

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

impl Editor {
    pub(super) fn find_targets(&mut self, cx: &mut App) {
        let text = self.state.read(cx).text();
        self.targets = if text.len() <= SOURCE_SIZE {
            runner::targets(&self.path, &text.to_string()).into()
        } else {
            Rc::from([])
        };
        let marks = RunMarks(Rc::clone(&self.targets));
        self.marks.set_provider(Rc::new(marks), cx);
    }

    pub(super) fn target_at(&self, position: Point<Pixels>, cx: &App) -> Option<&Target> {
        let hit = self.state.read(cx).hit_test(position)?;
        let on_icon = matches!(
            hit.area,
            InputHitArea::Gutter {
                column: Some(GutterColumn::Icons),
                ..
            }
        );
        let mut targets = self.targets.iter();
        targets.find(|target| on_icon && !hit.spacer && Some(target.line) == hit.row)
    }
}
