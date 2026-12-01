use crate::myprs::null_default;
use prw_core::clock;
use serde::Deserialize;

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HeadSession {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub role: String,
    #[serde(deserialize_with = "null_default")]
    pub yours: bool,
    #[serde(deserialize_with = "null_default")]
    pub live: bool,
    #[serde(deserialize_with = "null_default")]
    pub busy: bool,
    #[serde(deserialize_with = "null_default")]
    pub updated: i64,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub since: i64,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
}

impl HeadSession {
    pub fn now_words(&self, now: i64) -> String {
        if self.busy {
            return "live".into();
        }
        if !self.live {
            return self.state.clone();
        }
        let idle = (now - self.updated).max(0);
        if idle >= HOUR {
            format!("idle {} h", idle / HOUR)
        } else {
            format!("idle {} min", idle / MINUTE)
        }
    }

    pub fn since_words(&self) -> String {
        format!("since {}", clock::local_time(self.since))
    }
}
