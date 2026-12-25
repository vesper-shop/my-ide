use std::time::{Duration, Instant};

use runner::{Event, Process, Target};

fn shell(script: &str) -> Target {
    Target {
        name: "script".into(),
        file: "script".into(),
        line: 0,
        command: ["sh", "-c", script, "it's one"].map(String::from).into(),
        folder: std::env::temp_dir().canonicalize().unwrap(),
    }
}

#[test]
fn output_and_exit_code() {
    let (_process, events) = Process::start(&shell("pwd; echo \"$0\" >&2; exit 3")).unwrap();
    let mut lines = Vec::new();
    let status = loop {
        match events.recv_blocking().unwrap() {
            Event::Line(line) => lines.push(line),
            Event::Exit(status) => break status.unwrap(),
        }
    };
    let folder = std::env::temp_dir().canonicalize().unwrap();
    assert_eq!(lines, [folder.display().to_string(), "it's one".into()]);
    assert_eq!(status.exit_code(), 3);
}

#[test]
fn stopped_children() {
    let started = Instant::now();
    let (process, events) = Process::start(&shell("echo up; sleep 60; echo down")).unwrap();
    assert!(matches!(events.recv_blocking().unwrap(), Event::Line(line) if line == "up"));
    drop(process);
    assert!(
        matches!(events.recv_blocking().unwrap(), Event::Exit(Ok(status)) if !status.success())
    );
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn missing_program() {
    let mut target = shell("");
    target.command = vec!["no-such-program".into()];
    let (_process, events) = Process::start(&target).unwrap();
    let Event::Line(line) = events.recv_blocking().unwrap() else {
        panic!("no message");
    };
    assert!(line.contains("no-such-program"), "{line}");
}
