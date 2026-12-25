use std::io::{BufRead, BufReader, Lines, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// The built application, driven through `gpui_kit::driver`.
pub struct App {
    process: Child,
    commands: ChildStdin,
    replies: Lines<BufReader<ChildStdout>>,
}

impl App {
    pub fn launch(home: &Path, paths: &[&Path]) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_my-ide"))
            .args(paths)
            .env("HOME", home)
            .env("GPUI_KIT_DRIVER", "stdin")
            .env("GPUI_KIT_DRIVER_SIZE", "1000x700")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let commands = process.stdin.take().unwrap();
        let replies = BufReader::new(process.stdout.take().unwrap()).lines();
        Self {
            process,
            commands,
            replies,
        }
    }

    pub fn send(&mut self, command: &str) -> Value {
        writeln!(self.commands, "{command}").unwrap();
        let reply = self.replies.next().unwrap().unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["ok"], true, "{command}: {reply}");
        reply
    }

    /// Files, lists and searches arrive from background threads, so this waits for the element.
    pub fn element(&mut self, selector: &str) -> Value {
        let started = Instant::now();
        loop {
            let found = self.send(&format!("find {selector}"));
            if let Some(element) = found["elements"].get(0) {
                return element.clone();
            }
            assert!(started.elapsed() < TIMEOUT, "no {selector}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn title(&mut self) -> String {
        let windows = self.send("windows");
        windows["windows"][0]["title"].as_str().unwrap().to_string()
    }

    pub fn screenshot(&mut self, path: &Path) -> Vec<u8> {
        self.send(&format!("screenshot '{}'", path.display()));
        std::fs::read(path).unwrap()
    }

    pub fn quit(mut self) {
        self.send("quit");
        assert!(self.process.wait().unwrap().success());
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // A failed test leaves the application running.
        self.process.kill().ok();
        self.process.wait().ok();
    }
}
