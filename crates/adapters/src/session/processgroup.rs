use portable_pty::ChildKiller;
use prw_core::processtree::ProcessTree;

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

    pub fn stop(pid: Option<u32>, tree: Option<&ProcessTree>, killer: &mut dyn ChildKiller) {
        if let Some(pid) = pid {
            Self::term(pid);
        }
        ProcessTree::terminate(tree);
        let _ = killer.kill();
        if let Some(pid) = pid {
            Self::force(pid);
        }
    }

    #[cfg(unix)]
    fn signal(pid: u32, signal: libc::c_int) {
        if let Ok(pgid) = i32::try_from(pid) {
            if pgid > 0 {
                unsafe {
                    libc::kill(-pgid, signal);
                }
            }
        }
    }
}
