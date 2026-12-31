#![forbid(unsafe_code)]

#[cfg(unix)]
use rustix::process::{getpgrp, getpid, kill_process, kill_process_group, Pid, RawPid, Signal};
#[cfg(windows)]
use std::process::{Command, Stdio};

pub struct ProcessGroup(pub u32);

impl ProcessGroup {
    pub fn targets_other(&self, own: u32) -> bool {
        self.0 > 1 && self.0 != own
    }

    #[cfg(unix)]
    pub fn kill(&self) {
        let own = getpid();
        let Some(pid) = RawPid::try_from(self.0)
            .ok()
            .filter(|&raw| raw > 1)
            .and_then(Pid::from_raw)
            .filter(|&pid| pid != own)
        else {
            return;
        };
        if pid != getpgrp() {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let _ = kill_process(pid, Signal::KILL);
    }

    #[cfg(windows)]
    pub fn kill(&self) {
        if !self.targets_other(std::process::id()) {
            return;
        }
        if let Err(why) = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &self.0.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            eprintln!("processgroup: taskkill {} failed: {why}", self.0);
        }
        let ends = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while self.lives() && std::time::Instant::now() < ends {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[cfg(windows)]
    fn lives(&self) -> bool {
        prw_processes::Processes::snapshot().is_ok_and(|all| all.has(self.0))
    }
}
