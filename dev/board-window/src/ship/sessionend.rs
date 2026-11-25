// How a fix session ended, as `prw-dev run session` wrote it.
use serde_json::Value;

/// How a fix session ended (twin of `SessionEnd` in runner/ts/session.ts, the fields a ship reads): its last line, the model it
/// ran on, what cut it off (the usage limit, the network, the login, the API credit), whether its wait to start ended with the
/// item, and the wait a usage limit asks for ("again at 14:05")
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionEnd {
    pub result: String,
    pub model: String,
    pub limited: bool,
    pub offline: bool,
    pub login: bool,
    pub credit: bool,
    pub stopped: bool,
    pub limit_seconds: u64,
    pub limit_again: String,
}

impl SessionEnd {
    /// A fix session's end as `prw-dev run session` wrote it
    pub fn of(json: &Value) -> SessionEnd {
        let text = |value: &Value| value.as_str().unwrap_or("").to_string();
        let flag = |key: &str| json[key].as_bool().unwrap_or(false);
        SessionEnd {
            result: text(&json["result"]),
            model: text(&json["model"]),
            limited: flag("limited"),
            offline: flag("offline"),
            login: flag("login"),
            credit: flag("credit"),
            stopped: flag("stopped"),
            limit_seconds: json["limitWait"]["seconds"]
                .as_f64()
                .map_or(0, |seconds| seconds.max(0.0).ceil() as u64),
            limit_again: text(&json["limitWait"]["again"]),
        }
    }

    /// Whether the usage limit, the network, the login or the API credit cut the session off
    pub fn cut_off(&self) -> bool {
        self.limited || self.offline || self.login || self.credit
    }
}
