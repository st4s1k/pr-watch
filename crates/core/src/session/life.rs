use serde_json::Value;

use crate::session::ClientError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Life {
    Gone,
    There,
    Silent,
}

impl Life {
    pub fn of(result: &Result<Value, ClientError>) -> Self {
        match result {
            Ok(_) => Self::There,
            Err(ClientError::NotRunning(_)) => Self::Gone,
            Err(
                ClientError::Session { .. }
                | ClientError::BadAnswer { .. }
                | ClientError::NotAHost(_)
                | ClientError::Older(_)
                | ClientError::NoAnswer(_)
                | ClientError::NotTakingInput(_),
            ) => Self::Silent,
        }
    }
}

#[cfg(test)]
#[path = "tests/life.rs"]
mod tests;
