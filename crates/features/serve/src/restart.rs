use prw_core::open::Window;
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};

use crate::error::Restart;

pub struct NextServe<'a>(&'a StateDir);

impl<'a> NextServe<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    #[allow(clippy::disallowed_methods)]
    pub fn start(&self, reopen: Option<Window>) -> Result<(), Restart> {
        let program = std::env::current_exe().map_err(Restart::NoOwnPlace)?;
        let mut command = Command::new(program);
        command
            .arg("serve")
            .arg("--state-dir")
            .arg(self.0)
            .arg("--restarted")
            .args(reopen.iter().flat_map(|window| ["--reopen", window.word()]))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map(|_| ()).map_err(Restart::NotStarted)
    }
}
