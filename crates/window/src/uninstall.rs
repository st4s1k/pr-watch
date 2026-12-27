use crate::prw::Prw;
use crate::toolfeed::Presses;
pub use prw_answers::uninstall::{AppFate, Removed, UninstallAsk};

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
    Refused(String),
}

#[derive(Default)]
pub struct UninstallState {
    presses: Presses<Removed>,
    pub question: Question,
    pub in_app: bool,
    pub app: AppFate,
    ran: Option<AppFate>,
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
        };
        let sent = self.presses.send(UNINSTALL, || prw.uninstall(ask));
        if sent {
            self.question = Question::Running;
        }
    }

    pub fn take_ran(&mut self) -> Option<AppFate> {
        self.ran.take()
    }

    pub fn is_done(&self) -> bool {
        matches!(self.question, Question::Done(_))
    }

    pub fn poll(&mut self) {
        for (key, result) in self.presses.poll_with(|_| String::new()) {
            if key == UNINSTALL {
                match result {
                    Ok(removed) => {
                        self.ran = Some(removed.app);
                        self.question = Question::Done(removed);
                    }
                    Err(why) => self.question = Question::Refused(why),
                }
            }
        }
    }
}
