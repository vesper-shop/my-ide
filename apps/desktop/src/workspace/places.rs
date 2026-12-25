use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme, IndexPath, h_flex};
use gpui_kit::*;
use project::FileMatches;

use crate::editor::{Jump, Place};

pub struct Places {
    title: SharedString,
    root: PathBuf,
    files: Vec<FileMatches>,
    state: Entity<CommandState>,
}

impl EventEmitter<Jump> for Places {}

impl Places {
    pub fn new(
        title: String,
        root: PathBuf,
        files: Vec<FileMatches>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            title: title.into(),
            root,
            files,
            state: cx.new(|cx| CommandState::new(window, cx)),
        }
    }
}

impl Focusable for Places {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for Places {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let confirm = window.listener_for(&cx.entity(), |this, index: &IndexPath, _, cx| {
            if let Some((path, name)) = place(&this.root, &this.files, index) {
                let place = Some(Place::Bytes(name.start..name.start));
                cx.emit(Jump { path, place });
            }
        });
        let command = Command::new(&self.state)
            .placeholder(self.title.clone())
            .bordered(false)
            .rounded(cx.theme().radius_lg)
            .max_h(px(420.0))
            .on_confirm(move |index, window, cx| confirm(&index, window, cx));
        self.files.iter().map(group).fold(command, Command::group)
    }
}

pub fn group(file: &FileMatches) -> CommandGroup {
    let lines = file.lines.iter().map(|line| {
        let (number, text) = (line.number.to_string(), line.text.clone());
        let found = line.found.clone();
        CommandItem::new().label(text.clone()).child(move |_, cx| {
            let highlight = HighlightStyle {
                background_color: Some(cx.theme().selection),
                ..Default::default()
            };
            let text = StyledText::new(text.clone());
            let text = text.with_highlights([(found.clone(), highlight)]);
            let number = div()
                .flex_none()
                .w(px(36.0))
                .text_right()
                .text_color(cx.theme().muted_foreground)
                .child(number.clone());
            h_flex()
                .w_full()
                .gap_3()
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .child(number)
                .child(div().flex_1().truncate().child(text))
        })
    });
    CommandGroup::new().label(file.path.clone()).items(lines)
}

pub fn place(
    root: &Path,
    files: &[FileMatches],
    index: &IndexPath,
) -> Option<(PathBuf, Range<usize>)> {
    let file = files.get(index.section)?;
    let line = file.lines.get(index.row)?;
    Some((root.join(&file.path), line.range.clone()))
}
