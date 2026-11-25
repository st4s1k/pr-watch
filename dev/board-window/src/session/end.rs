// How a session ended, as its caller reads it.
use super::limitwait::LimitWait;
use serde::Serialize;

const WAITS_FOR_SOURCE: &str = "WAITS for a source";

/// How a session ended, as its caller reads it (JSON, with node's names): its result line ("" when none), its answer file,
/// whether the account's usage limit (Fable's alone: `fable_limit`), the network, its login or the API credit stopped it, how
/// long to wait for that limit, the model it ran on (the lane's; for "default" the one Claude Code said it started on, ""
/// when none), and whether its stop came while it waited to start again
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct End {
    pub result: String,
    pub answer: String,
    pub limited: bool,
    pub fable_limit: bool,
    pub offline: bool,
    pub login: bool,
    pub credit: bool,
    pub limit_wait: LimitWait,
    pub model: String,
    pub stopped: bool,
}

impl End {
    pub fn stopped(answer: String) -> End {
        End {
            answer,
            limit_wait: LimitWait::none(),
            stopped: true,
            ..End::default()
        }
    }

    pub fn waits_for_source() -> End {
        End {
            result: WAITS_FOR_SOURCE.to_string(),
            limit_wait: LimitWait::none(),
            ..End::default()
        }
    }

    pub fn waits(&self) -> bool {
        self.result == WAITS_FOR_SOURCE
    }

    /// Whether the usage limit, the network, the login or the API credit cut the session off
    pub fn cut_off(&self) -> bool {
        self.limited || self.offline || self.login || self.credit
    }
}
