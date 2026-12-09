use prw_core::programs::Programs;
use prw_types::failure::{usage, Failure};

#[derive(Clone)]
pub(crate) struct Running {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

pub(crate) struct Processes(pub Vec<Running>);

impl Processes {
    pub fn list(programs: &dyn Programs) -> Result<Self, Failure> {
        let said = programs
            .ps(&["-axwwo".into(), "pid=,ppid=,command=".into()])
            .map_err(|_| usage("ps did not answer"))?;
        Ok(Self(said.lines().filter_map(Self::line).collect()))
    }

    fn line(line: &str) -> Option<Running> {
        let mut words = line.split_whitespace();
        let (pid, ppid) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let command = words.collect::<Vec<_>>().join(" ");
        Some(Running { pid, ppid, command })
    }

    pub fn ancestors(&self, pid: u32) -> Vec<u32> {
        let parent_of = |pid: u32| self.0.iter().find(|one| one.pid == pid).map(|one| one.ppid);
        let mut ancestors = vec![];
        let mut at = pid;
        while let Some(up) = parent_of(at).filter(|up| *up != 0 && !ancestors.contains(up)) {
            ancestors.push(up);
            at = up;
        }
        ancestors
    }

    pub fn program(command: &str) -> &str {
        let first = command.split_whitespace().next().unwrap_or("");
        if first.starts_with("./") {
            first
        } else {
            first.rsplit('/').next().unwrap_or(first)
        }
    }
}
