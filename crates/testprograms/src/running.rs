use prw_processes::Processes;

pub struct Running;

impl Running {
    pub fn read() -> Option<Processes> {
        Self::listed().filter(|all| all.has(std::process::id()))
    }

    #[cfg(not(windows))]
    fn listed() -> Option<Processes> {
        let output = std::process::Command::new("ps")
            .args(Processes::PS)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        output.status.success().then(|| Processes::from_ps(&text))
    }

    #[cfg(windows)]
    fn listed() -> Option<Processes> {
        Processes::snapshot().ok()
    }
}
