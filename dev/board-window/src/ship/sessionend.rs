use crate::whole::Whole;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AuthEnd {
    pub login: bool,
    pub credit: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionEnd {
    pub result: String,
    pub model: String,
    pub limited: bool,
    pub offline: bool,
    pub auth: AuthEnd,
    pub stopped: bool,
    pub limit_seconds: u64,
    pub limit_again: String,
}

impl SessionEnd {
    pub fn of(json: &Value) -> SessionEnd {
        let text = |value: &Value| value.as_str().unwrap_or("").to_string();
        let flag = |key: &str| json[key].as_bool().unwrap_or(false);
        SessionEnd {
            result: text(&json["result"]),
            model: text(&json["model"]),
            limited: flag("limited"),
            offline: flag("offline"),
            auth: AuthEnd {
                login: flag("login"),
                credit: flag("credit"),
            },
            stopped: flag("stopped"),
            limit_seconds: json["limitWait"]["seconds"]
                .as_f64()
                .map_or(0, |seconds| Whole::unsigned(seconds.ceil())),
            limit_again: text(&json["limitWait"]["again"]),
        }
    }

    pub fn cut_off(&self) -> bool {
        self.limited || self.offline || self.auth.login || self.auth.credit
    }
}
