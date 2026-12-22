use prw_core::HostError;

const REASON: usize = 160;

pub(super) struct AccountAnswer;

impl AccountAnswer {
    pub(super) fn brief(why: &str) -> String {
        why.chars().take(REASON).collect()
    }

    pub(super) fn brief_error(error: HostError) -> HostError {
        match error {
            HostError::Halted(line) => HostError::Halted(Self::brief(&line)),
            HostError::Unreached { reach, why } => HostError::Unreached {
                reach,
                why: Self::brief(&why),
            },
            HostError::NoNode(line) => HostError::NoNode(Self::brief(&line)),
            HostError::Gone(line) => HostError::Gone(Self::brief(&line)),
            HostError::NotModified(line) => HostError::NotModified(Self::brief(&line)),
            HostError::Said(line) => HostError::Said(Self::brief(&line)),
            other @ (HostError::NoProgram
            | HostError::LoginUnknown
            | HostError::TimedOut
            | HostError::Garbled { .. }
            | HostError::NotJson
            | HostError::Json { .. }) => other,
        }
    }
}

#[cfg(test)]
#[path = "tests/account.rs"]
mod tests;
