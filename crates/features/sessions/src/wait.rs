use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Approval,
    Start,
}

impl Wait {
    pub fn until(self) -> &'static str {
        match self {
            Wait::Approval => "once you answered",
            Wait::Start => "once it is ready",
        }
    }
}

impl fmt::Display for Wait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Wait::Approval => "waits for your approval in its window",
            Wait::Start => "is still starting",
        })
    }
}
