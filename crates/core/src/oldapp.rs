use std::time::Duration;

use prw_types::computer::Computer;

use crate::patience::Patience;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OldApp {
    Gone,
    StillRunning,
}

impl OldApp {
    pub fn wait(pid: u32) -> OldApp {
        Self::wait_with(|| Computer::alive(pid), std::thread::sleep)
    }

    fn wait_with(alive: impl Fn() -> bool, pause: impl Fn(Duration)) -> OldApp {
        if Patience::RESTART.until(|| !alive(), pause) {
            OldApp::Gone
        } else {
            OldApp::StillRunning
        }
    }
}

#[cfg(test)]
#[path = "tests/oldapp.rs"]
mod tests;
