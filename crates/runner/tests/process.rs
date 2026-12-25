use std::time::{Duration, Instant};

use runner::{Event, Process, Target};

fn shell(script: &str) -> Target {
    Target {
        name: "script".into(),
        file: "script".into(),
        line: 0,
        command: ["sh", "-c", script, "it's one"].map(String::from).into(),
        folder: std::env::temp_dir(),
    }
}

#[test]
fn output_and_exit_code() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("a.txt"), "").unwrap();
    let mut target = shell("ls; echo \"$0\" >&2; exit 3");
    target.folder = folder.path().into();
    let (_process, events) = Process::start(&target).unwrap();
    let mut lines = Vec::new();
    let status = loop {
        match events.recv_blocking().unwrap() {
            Event::Line(line) => lines.push(line),
            Event::Exit(status) => break status.unwrap(),
        }
    };
    assert_eq!(lines, ["a.txt", "it's one"]);
    assert_eq!(status.exit_code(), 3);
}

#[test]
fn stopped_children() {
    let started = Instant::now();
    let (process, events) = Process::start(&shell("echo up; sleep 60; echo down")).unwrap();
    assert!(matches!(events.recv_blocking().unwrap(), Event::Line(line) if line == "up"));
    drop(process);
    assert!(matches!(
        events.recv_blocking().unwrap(),
        Event::Exit(Ok(_))
    ));
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn stubborn_program() {
    let script = "trap '' HUP; echo up; while true; do sleep 1; done";
    let (process, events) = Process::start(&shell(script)).unwrap();
    assert!(matches!(events.recv_blocking().unwrap(), Event::Line(line) if line == "up"));
    let started = Instant::now();
    drop(process);
    assert!(matches!(
        events.recv_blocking().unwrap(),
        Event::Exit(Ok(_))
    ));
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn missing_program() {
    let mut target = shell("");
    target.command = vec!["no-such-program".into()];
    let message = match Process::start(&target) {
        Ok((_process, events)) => match events.recv_blocking().unwrap() {
            Event::Line(line) => line,
            Event::Exit(status) => panic!("{status:?}"),
        },
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no-such-program"), "{message}");
}
