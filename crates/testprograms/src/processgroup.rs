#[cfg(unix)]
use rustix::process::{getpgrp, getpid};
#[cfg(windows)]
use std::process::{Command, Stdio};

pub struct ProcessGroup(pub u32);

impl ProcessGroup {
    #[cfg(unix)]
    pub fn kill(&self) {
        let own = getpid().as_raw_pid();
        let Some(pid) = libc::pid_t::try_from(self.0)
            .ok()
            .filter(|pid| *pid > 1 && *pid != own)
        else {
            return;
        };
        let own_group = getpgrp().as_raw_pid();
        if pid != own_group {
            unsafe { libc::kill(-pid, libc::SIGKILL) };
        }
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }

    #[cfg(windows)]
    pub fn kill(&self) {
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
