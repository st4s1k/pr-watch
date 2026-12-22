use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Approval,
    Start,
    Ended,
    Unread,
}

impl Wait {
    pub fn until(self) -> &'static str {
        match self {
            Wait::Approval => "once you answered",
            Wait::Start => "once it is ready",
            Wait::Ended => "when it runs again",
            Wait::Unread => "once it can be read",
        }
    }
}

impl fmt::Display for Wait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Wait::Approval => "waits for your approval in its window",
            Wait::Start => "is still starting",
            Wait::Ended => "has ended",
            Wait::Unread => "has a record PR Watch cannot read right now",
        })
    }
}
