use prw_processes::Processes;

use crate::process::Failed;

pub struct ProcessList;

impl ProcessList {
    #[cfg(not(windows))]
    pub fn read() -> Result<Processes, Failed> {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

        let mut command = std::process::Command::new("ps");
        command.args(Processes::PS);
        crate::process::run(command, "ps", LIMIT).map(|said| Processes::from_ps(&said.out))
    }

    #[cfg(windows)]
    pub fn read() -> Result<Processes, Failed> {
        Processes::snapshot()
            .map_err(|why| Failed::Said(format!("Windows did not list the processes: {why}")))
    }
}

#[cfg(test)]
#[path = "tests/processlist.rs"]
mod tests;
