use crate::cli::loginstatus::LoginStatus;
use crate::cli::noanswer::NoAnswer;
use crate::cli::standing::Standing;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Login {
    pub known: Option<LoginStatus>,
    pub no_answer: Option<NoAnswer>,
}

impl Login {
    pub fn standing(&self) -> Standing {
        match self.known {
            Some(LoginStatus::SignedIn(_, _)) => Standing::In,
            Some(LoginStatus::SignedOut(_)) => Standing::Out,
            Some(LoginStatus::NoAnswer(_)) | None => Standing::Unknown,
        }
    }

    pub fn problem(&self) -> Option<String> {
        self.known.clone().and_then(LoginStatus::problem)
    }

    pub fn account(&self) -> Option<&str> {
        match &self.known {
            Some(LoginStatus::SignedIn(account, _)) => Some(account),
            _ => None,
        }
    }

    pub fn end(&self) -> Option<i64> {
        match self.known {
            Some(LoginStatus::SignedIn(_, end)) => end,
            _ => None,
        }
    }

    pub fn failing(&self) -> bool {
        self.no_answer.is_some()
            || self
                .problem()
                .is_some_and(|why| !why.ends_with("is not installed"))
    }
}
