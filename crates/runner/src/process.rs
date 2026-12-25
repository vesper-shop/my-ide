use std::io::{BufRead, BufReader};

use async_channel::Receiver;
pub use portable_pty::ExitStatus;
use portable_pty::{ChildKiller, CommandBuilder, PtySize, native_pty_system};

use crate::Target;

// A program that prints faster than it is read has to wait.
const QUEUE: usize = 4096;
const SIZE: PtySize = PtySize {
    rows: 50,
    cols: 200,
    pixel_width: 0,
    pixel_height: 0,
};

pub enum Event {
    Line(String),
    Exit(std::io::Result<ExitStatus>),
}

/// A running program, which stops when this is dropped.
pub struct Process {
    killer: Box<dyn ChildKiller + Send + Sync>,
}

impl Process {
    pub fn start(target: &Target) -> anyhow::Result<(Self, Receiver<Event>)> {
        // Most programs hold back what they print to a pipe until they exit.
        let terminal = native_pty_system().openpty(SIZE)?;
        let mut command = CommandBuilder::new_default_prog();
        let shell = command.get_shell();
        // The login shell sets up the PATH, which an application opened from Finder lacks.
        command = CommandBuilder::new(shell);
        command.args(["-lc", r#"exec "$0" "$@""#]);
        command.args(&target.command);
        command.cwd(&target.folder);
        command.env("TERM", "dumb");
        let mut child = terminal.slave.spawn_command(command)?;
        let killer = child.clone_killer();
        let mut output = BufReader::new(terminal.master.try_clone_reader()?);
        let (events, receiver) = async_channel::bounded(QUEUE);
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            // Once the program is gone this reads nothing on macOS and fails on Linux.
            while matches!(output.read_until(b'\n', &mut bytes), Ok(count) if count > 0) {
                if events.send_blocking(Event::Line(line(&bytes))).is_err() {
                    break;
                }
                bytes.clear();
            }
            // Nobody is left to tell when the process was dropped.
            let _ = events.send_blocking(Event::Exit(child.wait()));
        });
        Ok((Self { killer }, receiver))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // It fails only for a program that has already exited.
        let _ = self.killer.kill();
    }
}

/// What a terminal would show for a printed line: progress bars rewrite theirs after a `\r`.
fn line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches(['\r', '\n']);
    let shown = text.rsplit_once('\r').map_or(text, |(_, shown)| shown);
    strip_ansi_escapes::strip_str(shown.replace('\t', "    "))
}

#[cfg(test)]
mod tests {
    use super::line;

    #[test]
    fn terminal_codes() {
        assert_eq!(line(b"plain \xe9\x92\x88\r\n"), "plain 针");
        assert_eq!(line(b"\x1b[1;31merror\x1b[0m: no\n"), "error: no");
        assert_eq!(line(b"10%\r100%\r\n"), "100%");
    }
}
