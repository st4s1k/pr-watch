use std::fmt;

use crate::jira::Fail;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedOut {
    NothingSaved,
    Unread(Fail),
}

impl fmt::Display for SignedOut {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingSaved => out.write_str("no Jira login"),
            Self::Unread(fail) => fail.fmt(out),
        }
    }
}

impl From<Fail> for SignedOut {
    fn from(fail: Fail) -> Self {
        match fail {
            Fail::NoSite(_) | Fail::NoLogin(_) => Self::NothingSaved,
            Fail::Refused(_)
            | Fail::Network { .. }
            | Fail::Failed { .. }
            | Fail::Unsupported(_) => Self::Unread(fail),
        }
    }
}
