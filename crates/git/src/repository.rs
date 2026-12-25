use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

#[derive(Clone)]
pub struct Repository {
    root: PathBuf,
}

impl Repository {
    pub fn containing(path: &Path) -> Option<Self> {
        let root = path.ancestors().find(|path| path.join(".git").exists())?;
        Some(Self { root: root.into() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn has_commits(&self) -> bool {
        let mut head = self.reading();
        output(head.args(["rev-parse", "--verify", "--quiet", "HEAD"])).is_ok()
    }

    /// Git for reading, which must not hold up a Git that the user runs meanwhile.
    pub(crate) fn reading(&self) -> Command {
        let mut command = git();
        command.env("GIT_OPTIONAL_LOCKS", "0");
        command.args(["-c", "core.quotepath=off"]);
        command.current_dir(&self.root);
        command
    }

    /// Git for what can start the user's own programs: hooks, filters, and helpers that sign or
    /// log in.
    pub(crate) fn working(&self) -> Command {
        let mut command = login_git();
        command.env("GIT_TERMINAL_PROMPT", "0");
        command.env("GIT_EDITOR", "true");
        command.env("GIT_ADVICE", "0");
        command.current_dir(&self.root);
        command
    }
}

#[cfg(unix)]
fn git() -> Command {
    Command::new("git")
}

/// The login shell sets up the PATH, which an application opened from the desktop lacks.
#[cfg(unix)]
fn login_git() -> Command {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mut command = Command::new(shell);
    command.args(["-lc", r#"exec "$0" "$@""#, "git"]);
    command
}

#[cfg(windows)]
fn git() -> Command {
    use std::os::windows::process::CommandExt;

    // CREATE_NO_WINDOW: a console would open for every command otherwise.
    let mut command = Command::new("git");
    command.creation_flags(0x0800_0000);
    command
}

#[cfg(windows)]
use git as login_git;

pub(crate) fn output(command: &mut Command) -> Result<String> {
    let command = command.stdin(Stdio::null());
    let output = command.output().context("Git could not be started")?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        // Conflicts are not among the errors but in what is printed.
        let error = String::from_utf8_lossy(&output.stderr);
        bail!("{}", format!("{}\n{}", error.trim(), text.trim()).trim());
    }
    Ok(text.into_owned())
}
