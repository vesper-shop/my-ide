use std::io::{Read, Result};
use std::sync::{Arc, Weak};
use std::time::Duration;

use anyhow::Context;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use portable_pty::{CommandBuilder, ExitStatus, PtySize, native_pty_system};

use crate::Target;

// A server needs a moment to shut down.
const PATIENCE: Duration = Duration::from_secs(3);
const SIZE: PtySize = PtySize {
    rows: 50,
    cols: 200,
    pixel_width: 0,
    pixel_height: 0,
};

pub struct Group {
    id: Pid,
    running: Weak<()>,
}

impl Group {
    pub fn start(
        target: &Target,
    ) -> anyhow::Result<(
        Self,
        impl FnOnce() -> Result<ExitStatus> + Send + use<>,
        impl Read + Send + use<>,
    )> {
        // Most programs hold back what they print to a pipe until they exit.
        let terminal = native_pty_system().openpty(SIZE)?;
        let mut command = CommandBuilder::new_default_prog();
        let shell = command.get_shell();
        // The login shell sets up the PATH, which an application opened from the desktop lacks.
        command = CommandBuilder::new(shell);
        command.args(["-lc", r#"exec "$0" "$@""#]);
        command.args(&target.command);
        command.cwd(&target.folder);
        command.env("TERM", "dumb");
        let mut child = terminal.slave.spawn_command(command)?;
        // The program leads the session of its terminal, and so the group with its children.
        let id = child.process_id().context("The program has no id")?;
        let token = Arc::new(());
        let group = Self {
            id: Pid::from_raw(id.try_into()?),
            running: Arc::downgrade(&token),
        };
        let wait = move || {
            let status = child.wait();
            drop(token);
            status
        };
        Ok((group, wait, terminal.master.try_clone_reader()?))
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // The id of a program that exited can belong to another one by now.
        if self.running.strong_count() == 0 {
            return;
        }
        let (id, running) = (self.id, self.running.clone());
        // Both signals fail only when the program exits meanwhile.
        let _ = killpg(id, Signal::SIGHUP);
        std::thread::spawn(move || {
            std::thread::sleep(PATIENCE);
            if running.strong_count() > 0 {
                let _ = killpg(id, Signal::SIGKILL);
            }
        });
    }
}
