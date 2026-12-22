use std::time::Duration;

use prw_types::computer::Computer;

const WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(200);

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
        let polls = WAIT.as_millis() / POLL.as_millis();
        for _ in 0..polls {
            if !alive() {
                return OldApp::Gone;
            }
            pause(POLL);
        }
        if alive() {
            OldApp::StillRunning
        } else {
            OldApp::Gone
        }
    }
}

#[cfg(test)]
#[path = "tests/oldapp.rs"]
mod tests;
