use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChainSession {
    pub id: String,
    pub cli: String,
    pub cli_name: String,
    pub cli_why: String,
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionProvider {
    pub cli: String,
    pub cli_name: String,
    pub cli_why: String,
    pub continued_from: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<ChainSession>,
}

impl SessionProvider {
    pub fn write_into(&self, target: &mut Value) {
        let Some(fields) = target.as_object_mut() else {
            return;
        };
        fields.insert("cli".into(), json!(self.cli));
        fields.insert("cliName".into(), json!(self.cli_name));
        fields.insert("cliWhy".into(), json!(self.cli_why));
        fields.insert("continuedFrom".into(), json!(self.continued_from));
        if self.sessions.len() > 1 {
            fields.insert("sessions".into(), json!(self.sessions));
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PastSession {
    pub at: Option<String>,
    pub started_at: Option<String>,
    pub queued_at: Option<String>,
    pub head: Option<String>,
    pub session: String,
    pub open: bool,
    pub cli: String,
    pub cli_name: String,
    pub cli_why: String,
    pub continued_from: String,
    pub why: Option<String>,
    pub ended: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<ChainSession>,
}

impl PastSession {
    pub fn json(&self, reviewed: &Value) -> Value {
        let mut out = json!({
            "at": self.at,
            "startedAt": self.started_at,
            "queuedAt": self.queued_at,
            "head": self.head,
            "session": self.session,
            "open": self.open,
            "cli": self.cli,
            "cliName": self.cli_name,
            "cliWhy": self.cli_why,
            "continuedFrom": self.continued_from,
            "why": self.why,
            "ended": self.ended,
            "reviewed": reviewed,
        });
        if self.sessions.len() > 1 {
            out["sessions"] = json!(self.sessions);
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveSession {
    pub fix: bool,
    pub who: String,
    pub name: String,
    pub doing: String,
    pub waits: String,
    pub on: String,
    pub cli: String,
    pub cli_name: String,
    pub cli_why: String,
    pub continued_from: String,
    pub busy: bool,
    pub now: String,
    pub now_since: Option<String>,
    pub said: String,
    pub text: String,
    pub title: String,
    pub watch: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<ChainSession>,
}

impl LiveSession {
    pub fn json(&self) -> Value {
        let mut out = json!({
            "fix": self.fix,
            "who": self.who,
            "name": self.name,
            "doing": self.doing,
            "waits": self.waits,
            "on": self.on,
            "cli": self.cli,
            "cliName": self.cli_name,
            "cliWhy": self.cli_why,
            "continuedFrom": self.continued_from,
            "busy": self.busy,
            "now": self.now,
            "nowSince": self.now_since,
            "said": self.said,
            "text": self.text,
            "title": self.title,
            "watch": self.watch,
        });
        if self.sessions.len() > 1 {
            out["sessions"] = json!(self.sessions);
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SolveSession {
    pub who: String,
    pub at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardSessions {
    pub past: Option<PastSession>,
    pub live: Vec<LiveSession>,
    pub provider: Option<SessionProvider>,
    pub solve: Option<SolveSession>,
}
