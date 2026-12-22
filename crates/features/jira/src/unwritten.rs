use prw_core::jira::Fail;
use prw_types::failure::Failure;

use crate::failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    WordsRefused,
    LoginRefused,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unwritten {
    pub cause: Cause,
    pub failure: Failure,
}

impl Unwritten {
    pub(crate) fn by_the_write(fail: Fail) -> Self {
        if fail.refuses_the_words() {
            Self {
                cause: Cause::WordsRefused,
                failure: failure(fail),
            }
        } else {
            fail.into()
        }
    }
}

impl From<Fail> for Unwritten {
    fn from(fail: Fail) -> Self {
        let cause = match fail {
            Fail::Refused(_) => Cause::LoginRefused,
            Fail::NoSite(_)
            | Fail::NoLogin(_)
            | Fail::Network { .. }
            | Fail::Failed { .. }
            | Fail::Unsupported(_) => Cause::Other,
        };
        Self {
            cause,
            failure: failure(fail),
        }
    }
}

impl From<Failure> for Unwritten {
    fn from(failure: Failure) -> Self {
        Self {
            cause: Cause::Other,
            failure,
        }
    }
}

impl From<Unwritten> for Failure {
    fn from(unwritten: Unwritten) -> Failure {
        unwritten.failure
    }
}
