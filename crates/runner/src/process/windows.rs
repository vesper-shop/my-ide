use std::io::{Read, Result};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use anyhow::Context;
use portable_pty::ExitStatus;
use win32job::{ExtendedLimitInfo, Job};

use crate::Target;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Group {
    _job: Job,
}

impl Group {
    pub fn start(
        target: &Target,
    ) -> anyhow::Result<(
        Self,
        impl FnOnce() -> Result<ExitStatus> + Send + use<>,
        impl Read + Send + use<>,
    )> {
        let (name, arguments) = target.command.split_first().context("Nothing to run")?;
        // A script names its program as on Unix, such as `/bin/sh`.
        let name = name.rsplit('/').next().unwrap_or(name);
        // Windows itself finds only `.exe` files, and package managers are scripts.
        let path = std::env::var_os("PATH");
        let program = which::which_in(name, path, &target.folder);
        let program = program.with_context(|| format!("Could not find {name}"))?;
        let (output, printed) = std::io::pipe()?;
        let mut command = Command::new(program);
        command
            .args(arguments)
            .current_dir(&target.folder)
            .env("TERM", "dumb")
            // Python holds back what it prints to a pipe until it exits.
            .env("PYTHONUNBUFFERED", "1")
            .stdin(Stdio::null())
            .stdout(printed.try_clone()?)
            .stderr(printed)
            .creation_flags(CREATE_NO_WINDOW);
        let mut child = command.spawn()?;
        // Windows ends the programs of a job once nobody holds it any more.
        let mut limits = ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = Job::create_with_limit_info(&limits)?;
        job.assign_process(child.as_raw_handle() as isize)?;
        let wait = move || child.wait().map(ExitStatus::from);
        Ok((Self { _job: job }, wait, output))
    }
}
