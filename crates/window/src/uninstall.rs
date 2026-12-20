use crate::prw::Prw;
use crate::toolfeed::TypedPresses;
pub use prw_answers::uninstall::{Removed, UninstallAsk};

const UNINSTALL: &str = "uninstall";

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
    presses: TypedPresses<Removed>,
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
        let ask = UninstallAsk {
            keep,
            in_app: self.in_app,
            preview: false,
        };
        let sent = self.presses.send(UNINSTALL, || prw.uninstall(ask));
        if sent {
            self.question = Question::Running;
        }
    }

    pub fn take_ran(&mut self) -> bool {
        std::mem::take(&mut self.ran)
    }

    pub fn poll(&mut self) {
        for (key, result) in self.presses.poll_with(|_| String::new()) {
            if key == UNINSTALL {
                match result {
                    Ok(removed) => {
                        self.ran = true;
                        self.question = Question::Done(removed);
                    }
                    Err(why) => {
                        let lines = if why.is_empty() {
                            Vec::new()
                        } else {
                            vec![why]
                        };
                        self.question = Question::Done(Removed {
                            lines,
                            left: vec!["the uninstall did not finish".into()],
                        });
                    }
                }
            }
        }
    }
}
