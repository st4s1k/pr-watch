use crate::processtree::ProcessTree;

pub struct ProcessGroup;

impl ProcessGroup {
    #[cfg(unix)]
    pub fn term(pid: u32) {
        Self::signal(pid, libc::SIGTERM);
    }

    #[cfg(not(unix))]
    pub fn term(_pid: u32) {}

    #[cfg(unix)]
    pub fn force(pid: u32) {
        Self::signal(pid, libc::SIGKILL);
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
    fn target_pgid(pid: u32, own_pgrp: libc::pid_t) -> Option<libc::pid_t> {
        libc::pid_t::try_from(pid)
            .ok()
            .filter(|&pgid| pgid > 1 && pgid != own_pgrp)
    }

    #[cfg(unix)]
    fn signal(pid: u32, signal: libc::c_int) {
        let own_pgrp = rustix::process::getpgrp().as_raw_pid();
        if let Some(pgid) = Self::target_pgid(pid, own_pgrp) {
            unsafe {
                libc::kill(-pgid, signal);
            }
        }
    }
}

#[cfg(all(test, unix))]
#[path = "tests/processgroup.rs"]
mod tests;
