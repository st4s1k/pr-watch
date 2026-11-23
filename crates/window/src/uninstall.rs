// Uninstall PR Watch (`POST /api/setup/uninstall`): it asks first, then says what `prw` did and what still runs. The window keeps
// the question, the press in flight and the words it left; `prw` works out the words and does the work.
use crate::prw::{Prw, Told};
use crate::toolfeed::Presses;
use serde_json::json;

/// The press key of Uninstall.
const UNINSTALL: &str = "uninstall";

/// What `prw` did on an uninstall: its lines, and what still runs (empty when nothing does).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub lines: Vec<String>,
    pub left: Vec<String>,
}

impl Removed {
    fn of(told: &Told) -> Removed {
        let list = |name: &str| -> Vec<String> {
            told.body[name]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|line| line.as_str().map(String::from))
                .collect()
        };
        let mut removed = Removed {
            lines: list("lines"),
            left: list("left"),
        };
        if !told.ok {
            removed.left.push("the uninstall did not finish".into());
        }
        removed
    }

    /// The uninstall ended with something still running, or did not finish.
    pub fn unfinished(&self) -> bool {
        !self.left.is_empty()
    }
}

/// Where the Uninstall question stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Question {
    #[default]
    Closed,
    /// Asked: `keep` is the Keep my settings box.
    Asking { keep: bool },
    /// Sent, not answered.
    Running,
    /// Answered.
    Done(Removed),
}

/// What the window keeps of the Uninstall press.
#[derive(Default)]
pub struct UninstallState {
    presses: Presses,
    pub question: Question,
    /// The window is the PR Watch app: the press says so (`inApp`), and `prw` words the result as for an app that moves itself
    /// to the Trash.
    pub in_app: bool,
    /// The uninstall ran (answered ok) and the app has not been told.
    ran: bool,
}

impl UninstallState {
    /// Uninstall PR Watch pressed: asks first, with the settings kept.
    pub fn ask(&mut self) {
        if self.question == Question::Closed {
            self.question = Question::Asking { keep: true };
        }
    }

    /// Cancel, Escape, a click outside or Close.
    pub fn close(&mut self) {
        if !matches!(self.question, Question::Running) {
            self.question = Question::Closed;
        }
    }

    /// The yes: `prw` uninstalls, keeping the settings or not.
    pub fn uninstall(&mut self, keep: bool, prw: &dyn Prw) {
        let mut body = json!({"keep": keep});
        if self.in_app {
            body["inApp"] = json!(true);
        }
        let sent = self.presses.send(UNINSTALL, || {
            prw.tool_post("/api/setup/uninstall".into(), body)
        });
        if sent {
            self.question = Question::Running;
        }
    }

    pub fn is_busy(&self) -> bool {
        self.presses.is_busy()
    }

    /// Whether the uninstall ran since the last call: the app is told once.
    pub fn take_ran(&mut self) -> bool {
        std::mem::take(&mut self.ran)
    }

    /// Takes the answers that came.
    pub fn poll(&mut self) {
        for (key, told) in self.presses.poll() {
            if key == UNINSTALL {
                self.ran |= told.ok;
                self.question = Question::Done(Removed::of(&told));
            }
        }
    }
}
