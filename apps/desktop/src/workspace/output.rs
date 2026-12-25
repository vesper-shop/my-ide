use std::time::Duration;

use async_channel::Receiver;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Editor, EditorState, RopeExt as _};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;
use runner::{Event, ExitStatus, Process, Target};

use super::tool;
use crate::actions::{Stop, ToggleOutput};

const LINE_LIMIT: usize = 5000;
// A program can print thousands of lines a second, and each update draws the window.
const PAUSE: Duration = Duration::from_millis(50);

pub struct Output {
    target: Option<Target>,
    status: SharedString,
    text: Entity<EditorState>,
    is_following: bool,
    /// The size of the text when the last lines came.
    size: Size<Pixels>,
    process: Option<Process>,
    running: Task<()>,
}

impl Output {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            status: "".into(),
            text: empty_text(window, cx),
            is_following: true,
            size: Size::default(),
            process: None,
            running: Task::ready(()),
        }
    }

    pub fn is_running(&self) -> bool {
        self.process.is_some()
    }

    pub fn start(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(&Stop, window, cx);
        self.target = Some(target.clone());
        let previous = std::mem::replace(&mut self.running, Task::ready(()));
        self.running = cx.spawn_in(window, async move |this, cx| {
            // The old program may still hold the port that the new one needs.
            previous.await;
            let events = this.update_in(cx, |this, window, cx| this.launch(&target, window, cx));
            let Ok(Some(events)) = events else { return };
            while let Ok(event) = events.recv().await {
                let mut batch = vec![event];
                batch.extend(std::iter::from_fn(|| events.try_recv().ok()));
                this.update_in(cx, |this, window, cx| this.receive(batch, window, cx))
                    .ok();
                cx.background_executor().timer(PAUSE).await;
            }
        });
    }

    pub fn stop(&mut self, _: &Stop, _: &mut Window, cx: &mut Context<Self>) {
        if self.process.take().is_some() {
            self.status = "Stopping".into();
            cx.notify();
        }
    }

    fn launch(
        &mut self,
        target: &Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Receiver<Event>> {
        cx.notify();
        self.text = empty_text(window, cx);
        self.is_following = true;
        match Process::start(target) {
            Ok((process, events)) => {
                self.status = "Running".into();
                self.process = Some(process);
                Some(events)
            }
            Err(error) => {
                self.status = format!("Could not start: {error}").into();
                None
            }
        }
    }

    fn receive(&mut self, events: Vec<Event>, window: &mut Window, cx: &mut Context<Self>) {
        let mut lines = String::new();
        for event in events {
            match event {
                Event::Line(line) => {
                    lines.push_str(&line);
                    lines.push('\n');
                }
                // A program can catch the signal to stop and exit with any code.
                Event::Exit(_) if self.process.take().is_none() => self.status = "Stopped".into(),
                Event::Exit(status) => self.status = ending(status).into(),
            }
        }
        self.append(lines, window, cx);
        cx.notify();
    }

    fn append(&mut self, lines: String, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| {
            // Resizing moves the end out of view too, but then nobody scrolled away from it.
            let size = std::mem::replace(&mut self.size, text.input_bounds().size);
            if size == self.size {
                self.is_following = is_at_end(text);
            }

            let mut selection = text.selected_range();
            let mut scroll = text.scroll_y_f64();
            let end = text.text().len();
            text.set_selected_range(end..end, cx);
            text.insert(lines, window, cx);
            let count = text.text().lines_len();
            if count > 2 * LINE_LIMIT {
                let first = count - LINE_LIMIT;
                let removed = text.text().line_start_offset(first);
                let rows = text.display_map().buffer_line_to_display_row(first);
                let height = text.line_height().unwrap_or_default() * rows;
                text.set_selected_range(0..removed, cx);
                text.replace("", window, cx);
                selection.start = selection.start.saturating_sub(removed);
                selection.end = selection.end.saturating_sub(removed);
                scroll += height.as_f32() as f64;
            }
            if self.is_following && selection.is_empty() {
                let end = text.text().len();
                selection = end..end;
                scroll = f32::MIN.into();
            }
            text.set_selected_range(selection, cx);
            text.set_scroll_y_f64(scroll, cx);
        });
    }
}

fn empty_text(window: &mut Window, cx: &mut Context<Output>) -> Entity<EditorState> {
    cx.new(|cx| {
        EditorState::new(window, cx)
            .line_number(false)
            .folding(false)
            .indent_guides(false)
            .soft_wrap(true)
            .scroll_beyond_last_line(Some(0))
    })
}

fn is_at_end(text: &EditorState) -> bool {
    let height = text.input_bounds().size.height.as_f32() as f64;
    text.content_height_f64() + text.scroll_y_f64() - height < 1.0
}

fn ending(status: std::io::Result<ExitStatus>) -> String {
    match status {
        Ok(status) if status.success() => "Finished".into(),
        Ok(status) => match status.signal() {
            Some(signal) => signal.into(),
            None => format!("Exit code {}", status.exit_code()),
        },
        Err(error) => format!("Lost the program: {error}"),
    }
}

impl Render for Output {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let command = self.target.iter().map(|target| target.command.join(" "));
        let header = h_flex()
            .flex_none()
            .gap_3()
            .h(px(36.0))
            .pl(px(20.0))
            .pr_2()
            .text_xs()
            .children(command.map(|command| div().truncate().child(command)))
            .child(
                div()
                    .flex_1()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.status.clone()),
            )
            .child(tool(
                "hide-output",
                IconName::X,
                "Hide output",
                &ToggleOutput,
            ));
        let text = Editor::new(&self.text)
            .appearance(false)
            .bordered(false)
            .readonly(true)
            .aria_label("Output")
            .text_xs()
            .h(relative(1.0));
        v_flex()
            .size_full()
            .child(header)
            .child(div().flex_1().min_h_0().px_2().child(text))
    }
}

#[cfg(test)]
impl Output {
    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn text(&self, cx: &App) -> String {
        self.text.read(cx).text().to_string()
    }

    pub fn visible_lines(&self, cx: &App) -> Vec<String> {
        let text = self.text.read(cx);
        let rows = text.visible_row_range().unwrap();
        let lines = rows.map(|row| text.text().slice_line(row).to_string());
        lines.collect()
    }
}
