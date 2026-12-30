#![forbid(unsafe_code)]

use portable_pty::{Child, ChildKiller};
use prw_core::processgroup::ProcessGroup;
use prw_core::processtree::ProcessTree;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Now,
    Before,
}

pub(super) struct Program {
    pid: Option<u32>,
    tree: Option<ProcessTree>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    stopping: bool,
}

impl Program {
    pub(super) fn of(child: &dyn Child) -> Self {
        let pid = child.process_id();
        Self {
            pid,
            tree: pid.and_then(ProcessTree::attach),
            killer: child.clone_killer(),
            stopping: false,
        }
    }

    pub(super) fn ask_to_stop(&mut self) -> Asked {
        if self.stopping {
            return Asked::Before;
        }
        self.stopping = true;
        ProcessTree::terminate(self.tree.as_ref());
        if let Some(pid) = self.pid {
            ProcessGroup::term(pid);
        }
        if let Err(why) = self.killer.kill() {
            tracing::debug!(pid = self.pid, %why, "could not kill session program");
        }
        Asked::Now
    }

    pub(super) fn kill(&self) {
        ProcessTree::terminate(self.tree.as_ref());
        if let Some(pid) = self.pid {
            ProcessGroup::force(pid);
        }
    }

    pub(super) fn wait_for_end(child: &mut dyn Child) {
        #[cfg(unix)]
        if child.process_id().is_some_and(ended_and_not_reaped) {
            return;
        }
        if let Err(why) = child.wait() {
            tracing::debug!(pid = child.process_id(), %why, "could not wait for session program");
        }
    }
}

#[cfg(unix)]
fn ended_and_not_reaped(pid: u32) -> bool {
    use rustix::io::Errno;
    use rustix::process::{waitid, Pid, WaitId, WaitIdOptions};

    let raw = match i32::try_from(pid) {
        Ok(raw) => raw,
        Err(why) => {
            tracing::debug!(pid, %why, "session program pid out of range");
            return false;
        }
    };
    let Some(pid) = Pid::from_raw(raw) else {
        return false;
    };
    loop {
        match waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        ) {
            Ok(_) => return true,
            Err(Errno::INTR) => {}
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
#[path = "tests/program.rs"]
mod tests;
