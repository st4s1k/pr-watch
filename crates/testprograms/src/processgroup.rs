#[cfg(windows)]
use std::process::{Command, Stdio};

pub struct ProcessGroup(pub u32);

impl ProcessGroup {
    #[cfg(unix)]
    pub fn kill(&self) {
        if let Some(group) = libc::pid_t::try_from(self.0)
            .ok()
            .filter(|group| *group > 1)
        {
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
    }

    #[cfg(windows)]
    pub fn kill(&self) {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &self.0.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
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
