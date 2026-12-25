#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::io::{BufRead, BufReader};

use async_channel::Receiver;
pub use portable_pty::ExitStatus;

#[cfg(unix)]
use self::unix::Group;
#[cfg(windows)]
use self::windows::Group;
use crate::Target;

// A program that prints faster than it is read has to wait.
const QUEUE: usize = 4096;

pub enum Event {
    Line(String),
    Exit(std::io::Result<ExitStatus>),
}

/// A running program, which stops when this is dropped, with the programs it started.
pub struct Process {
    _group: Group,
}

impl Process {
    pub fn start(target: &Target) -> anyhow::Result<(Self, Receiver<Event>)> {
        let (group, wait, output) = Group::start(target)?;
        let mut output = BufReader::new(output);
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
            let status = wait();
            // Nobody is left to tell when the process was dropped.
            let _ = events.send_blocking(Event::Exit(status));
        });
        Ok((Self { _group: group }, receiver))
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
