use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub when: String,
    pub checks: Vec<Check>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Vec<Moved>>,
}

impl Health {
    pub fn parse(body: &str) -> Result<Health, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub level: String,
    pub name: String,
    pub text: String,
    pub fix: String,
    pub sign_in: String,
    pub command: String,
}

impl Check {
    pub fn word(&self) -> &str {
        let words = [("green", "OK"), ("amber", "Warning"), ("red", "Problem")];
        words
            .into_iter()
            .find_map(|(level, word)| (self.level == level).then_some(word))
            .unwrap_or(self.level.as_str())
    }

    pub fn fix_shown(&self) -> Option<&str> {
        (self.level != "green" && !self.fix.is_empty()).then_some(self.fix.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moved {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HealthProblem {
    pub id: String,
    pub text: String,
    pub rule: String,
    pub owner: String,
    pub since: Option<String>,
    pub detail: String,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthReport {
    pub ok: bool,
    pub green: bool,
    #[serde(flatten)]
    pub health: Health,
    pub problems: Vec<HealthProblem>,
}
