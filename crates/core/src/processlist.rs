use prw_processes::Processes;

use crate::process::Failed;

pub struct ProcessList;

impl ProcessList {
    #[cfg(not(windows))]
    pub fn read() -> Result<Processes, Failed> {
        Self::read_ps("ps")
    }

    #[cfg(not(windows))]
    pub fn read_system() -> Result<Processes, Failed> {
        let program = ["/bin/ps", "/usr/bin/ps"]
            .into_iter()
            .find(|path| std::path::Path::new(path).is_file())
            .unwrap_or("ps");
        Self::read_ps(program)
    }

    #[cfg(not(windows))]
    fn read_ps(program: &str) -> Result<Processes, Failed> {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

        let mut command = std::process::Command::new(program);
        command.args(Processes::PS);
        crate::process::run(command, "ps", LIMIT).map(|said| Processes::from_ps(&said.out))
    }

    #[cfg(windows)]
    pub fn read() -> Result<Processes, Failed> {
        Processes::snapshot()
            .map_err(|why| Failed::Said(format!("Windows did not list the processes: {why}")))
    }

    #[cfg(windows)]
    pub fn read_system() -> Result<Processes, Failed> {
        Self::read()
    }
}

#[cfg(test)]
#[path = "tests/processlist.rs"]
mod tests;
