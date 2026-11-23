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
        let body = json!({"keep": keep});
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

    /// Takes the answers that came.
    pub fn poll(&mut self) {
        for (key, told) in self.presses.poll() {
            if key == UNINSTALL {
                self.question = Question::Done(Removed::of(&told));
            }
        }
    }
}
