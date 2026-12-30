#![forbid(unsafe_code)]

use crate::processtree::ProcessTree;
#[cfg(unix)]
use rustix::process::{Pid, Signal};

pub struct ProcessGroup;

impl ProcessGroup {
    #[cfg(unix)]
    pub fn term(pid: u32) {
        Self::signal(pid, Signal::TERM);
    }

    #[cfg(not(unix))]
    pub fn term(_pid: u32) {}

    #[cfg(unix)]
    pub fn force(pid: u32) {
        Self::signal(pid, Signal::KILL);
    }

    #[cfg(not(unix))]
    pub fn force(_pid: u32) {}

    pub fn stop(pid: Option<u32>, tree: Option<&ProcessTree>, kill: impl FnOnce()) {
        if let Some(pid) = pid {
            Self::term(pid);
        }
        ProcessTree::terminate(tree);
        kill();
        if let Some(pid) = pid {
            Self::force(pid);
        }
    }

    #[cfg(unix)]
    fn target_pgid(pid: u32, own_pgrp: Pid) -> Option<Pid> {
        let Ok(raw) = i32::try_from(pid) else {
            return None;
        };
        if raw <= 1 {
            return None;
        }
        Pid::from_raw(raw).filter(|&pgid| pgid != own_pgrp)
    }

    #[cfg(unix)]
    fn signal(pid: u32, signal: Signal) {
        let own_pgrp = rustix::process::getpgrp();
        if let Some(pgid) = Self::target_pgid(pid, own_pgrp) {
            if let Err(err) = rustix::process::kill_process_group(pgid, signal) {
                if err != rustix::io::Errno::SRCH {
                    tracing::debug!(
                        pgid = pgid.as_raw_pid(),
                        ?signal,
                        %err,
                        "process group signal failed"
                    );
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
#[path = "tests/processgroup.rs"]
mod tests;
