use std::fmt;
use std::sync::mpsc::SyncSender;

#[derive(Clone)]
pub struct LoginReply(SyncSender<Option<Result<(), String>>>);

impl LoginReply {
    pub fn new(sender: SyncSender<Option<Result<(), String>>>) -> Self {
        Self(sender)
    }

    pub fn send(&self, outcome: Option<Result<(), String>>) {
        let _ = self.0.try_send(outcome);
    }
}

impl fmt::Debug for LoginReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LoginReply")
    }
}

impl PartialEq for LoginReply {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for LoginReply {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leave {
    Quit,
    Uninstall(Option<LoginReply>),
    Restart,
}

impl Leave {
    pub const fn reason(&self) -> &'static str {
        match self {
            Leave::Quit => "prw quit / api",
            Leave::Uninstall(_) => "prw uninstall",
            Leave::Restart => "stuck check",
        }
    }
}
