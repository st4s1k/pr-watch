use crate::prw::{Prw, Told};
use crate::toolfeed::Presses;
use serde_json::json;

const UNINSTALL: &str = "uninstall";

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

    pub fn unfinished(&self) -> bool {
        !self.left.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Question {
    #[default]
    Closed,
    Asking {
        keep: bool,
    },
    Running,
    Done(Removed),
}

#[derive(Default)]
pub struct UninstallState {
    presses: Presses,
    pub question: Question,
    pub in_app: bool,
    ran: bool,
}

impl UninstallState {
    pub fn ask(&mut self) {
        if self.question == Question::Closed {
            self.question = Question::Asking { keep: true };
        }
    }

    pub fn close(&mut self) {
        if !matches!(self.question, Question::Running) {
            self.question = Question::Closed;
        }
    }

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

    pub fn take_ran(&mut self) -> bool {
        std::mem::take(&mut self.ran)
    }

    pub fn poll(&mut self) {
        for (key, told) in self.presses.poll() {
            if key == UNINSTALL {
                self.ran |= told.ok;
                self.question = Question::Done(Removed::of(&told));
            }
        }
    }
}
