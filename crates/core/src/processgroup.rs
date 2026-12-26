use crate::processtree::ProcessTree;

pub struct ProcessGroup;

impl ProcessGroup {
    pub fn term(pid: u32) {
        #[cfg(unix)]
        Self::signal(pid, libc::SIGTERM);
        #[cfg(not(unix))]
        let _ = pid;
    }

    pub fn force(pid: u32) {
        #[cfg(unix)]
        Self::signal(pid, libc::SIGKILL);
        #[cfg(not(unix))]
        let _ = pid;
    }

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
        let own_pgrp = unsafe { libc::getpgrp() };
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
