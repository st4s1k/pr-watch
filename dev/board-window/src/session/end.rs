use super::limitwait::LimitWait;
use serde::Serialize;

const WAITS_FOR_SOURCE: &str = "WAITS for a source";

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Cutoff {
    pub fable_limit: bool,
    pub login: bool,
    pub credit: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResumeSid {
    pub sid: String,
    pub agy: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub guard_dir: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct End {
    pub result: String,
    pub answer: String,
    pub limited: bool,
    pub offline: bool,
    #[serde(flatten)]
    pub cutoff: Cutoff,
    pub limit_wait: LimitWait,
    pub model: String,
    pub stopped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume: Option<Box<ResumeSid>>,
}

impl End {
    pub const WAITS: &str = WAITS_FOR_SOURCE;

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

    pub fn cannot_start(&self) -> bool {
        self.waits() || self.stopped
    }

    pub fn cut_off(&self) -> bool {
        self.limited || self.offline || self.cutoff.login || self.cutoff.credit
    }
}
