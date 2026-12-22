use crate::jira::Fail;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedOut {
    NothingSaved,
    Unread(Fail),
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
