use crate::session::chain::Chain;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const FILE: &str = "sources.json";
const ORDER_VERSION: u64 = 2;
pub const NEON: &str = "gemini-4-neon";
const DEFAULT_EQUAL: [(&str, &str, &str, &str); 10] = [
    ("sonnet", "low", NEON, "low"),
    ("sonnet", "medium", NEON, "low"),
    ("sonnet", "high", NEON, "low"),
    ("sonnet", "xhigh", NEON, "medium"),
    ("sonnet", "max", NEON, "medium"),
    ("opus", "medium", NEON, "medium"),
    ("opus", "high", NEON, "medium"),
    ("opus", "xhigh", NEON, "high"),
    ("opus", "max", NEON, "high"),
    ("fable", "high", NEON, "xhigh"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EqualPair {
    pub from_model: String,
    pub from_effort: String,
    pub to_model: String,
    pub to_effort: String,
}

pub fn default_equal() -> Vec<EqualPair> {
    DEFAULT_EQUAL
        .iter()
        .map(|(fm, fe, tm, te)| EqualPair {
            from_model: (*fm).to_string(),
            from_effort: (*fe).to_string(),
            to_model: (*tm).to_string(),
            to_effort: (*te).to_string(),
        })
        .collect()
}

fn saved_equal(all: &Value) -> Vec<EqualPair> {
    let Some(list) = all.get("equal").and_then(Value::as_array) else {
        return default_equal();
    };
    let word = |side: &Value, key: &str| side.get(key).and_then(Value::as_str).map(str::to_string);
    list.iter()
        .filter_map(|row| {
            let (from, to) = (row.get("from")?, row.get("to")?);
            Some(EqualPair {
                from_model: word(from, "model")?,
                from_effort: word(from, "effort")?,
                to_model: word(to, "model")?,
                to_effort: word(to, "effort")?,
            })
        })
        .collect()
}

pub fn through_equal(rows: &[EqualPair], model: &str, effort: &str) -> (String, String) {
    let alias = |m: &str| Chain::claude_alias(m).unwrap_or(m).to_string();
    let want = alias(model);
    rows.iter()
        .find(|row| alias(&row.from_model) == want && row.from_effort == effort)
        .map_or_else(
            || (NEON.to_string(), effort.to_string()),
            |row| (row.to_model.clone(), row.to_effort.clone()),
        )
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pool {
    Claude,
    Gemini,
}

impl Pool {
    pub fn prefix(self) -> &'static str {
        match self {
            Pool::Claude => "claude-",
            Pool::Gemini => "gemini-",
        }
    }

    pub fn of_model(model: &str) -> Option<Pool> {
        [Pool::Claude, Pool::Gemini]
            .into_iter()
            .find(|pool| model.starts_with(pool.prefix()))
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Way {
    Subscription,
    Api,
}

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default,
)]
pub enum Step {
    Api,
    Agy(Pool, Way),
    #[default]
    Subscription,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Subscription,
        Step::Api,
        Step::Agy(Pool::Claude, Way::Api),
        Step::Agy(Pool::Gemini, Way::Api),
    ];

    pub const AGY: [Step; 4] = [
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Agy(Pool::Claude, Way::Api),
        Step::Agy(Pool::Gemini, Way::Api),
    ];

    pub fn word(&self) -> &'static str {
        match self {
            Step::Agy(Pool::Claude, Way::Subscription) => "antigravity-claude-subscription",
            Step::Agy(Pool::Gemini, Way::Subscription) => "antigravity-gemini-subscription",
            Step::Subscription => "subscription",
            Step::Api => "api",
            Step::Agy(Pool::Claude, Way::Api) => "antigravity-claude-api",
            Step::Agy(Pool::Gemini, Way::Api) => "antigravity-gemini-api",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Step::Agy(Pool::Claude, Way::Subscription) => "Antigravity Claude subscription",
            Step::Agy(Pool::Gemini, Way::Subscription) => "Antigravity Gemini subscription",
            Step::Subscription => "Claude subscription",
            Step::Api => "Claude API credit",
            Step::Agy(Pool::Claude, Way::Api) => "Antigravity Claude API",
            Step::Agy(Pool::Gemini, Way::Api) => "Antigravity Gemini API",
        }
    }

    pub fn text(&self) -> String {
        self.word().into()
    }

    pub fn parse(text: &str) -> Option<Step> {
        let text = text.trim();
        if let Some(step) = Self::ALL.into_iter().find(|step| step.word() == text) {
            return Some(step);
        }
        let model = text.strip_prefix("antigravity ")?.trim();
        (!model.is_empty()).then(|| {
            Step::Agy(
                Pool::of_model(model).unwrap_or(Pool::Gemini),
                Way::Subscription,
            )
        })
    }

    pub fn source(&self) -> &'static str {
        match self {
            Step::Api => "api",
            Step::Agy(..) => "antigravity",
            Step::Subscription => "subscription",
        }
    }

    pub fn cli(&self) -> prw_core::cli::Cli {
        match self {
            Step::Agy(..) => prw_core::cli::Cli::Agy,
            Step::Subscription | Step::Api => prw_core::cli::Cli::Claude,
        }
    }

    pub fn is_agy(&self) -> bool {
        matches!(self, Step::Agy(..))
    }

    pub fn is_agy_signin(&self) -> bool {
        matches!(self, Step::Agy(_, Way::Subscription))
    }

    pub fn paced(&self) -> bool {
        matches!(self, Step::Subscription | Step::Agy(_, Way::Subscription))
    }

    pub fn is_api(&self) -> bool {
        matches!(self, Step::Api | Step::Agy(_, Way::Api))
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            Step::Subscription => "Claude subscription",
            Step::Api => "Claude API credit",
            Step::Agy(Pool::Claude, Way::Subscription) => "Antigravity Claude",
            Step::Agy(Pool::Gemini, Way::Subscription) => "Antigravity Gemini",
            Step::Agy(Pool::Claude, Way::Api) => "Antigravity Claude API",
            Step::Agy(Pool::Gemini, Way::Api) => "Antigravity Gemini API",
        }
    }

    pub fn from_short_name(name: &str) -> Option<Step> {
        Self::ALL.into_iter().find(|step| step.short_name() == name)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Orders {
    pub plan: Vec<Step>,
    pub build: Vec<Step>,
    #[serde(default = "yes")]
    pub mirror: bool,
    #[serde(default)]
    pub gate_fallback: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<Step>,
}

fn yes() -> bool {
    true
}

impl Orders {
    pub fn defaults() -> Orders {
        Orders {
            plan: Step::ALL.to_vec(),
            build: Step::ALL.to_vec(),
            mirror: true,
            gate_fallback: false,
            pinned: None,
        }
    }

    pub fn of(&self, stage: &str) -> &[Step] {
        if stage == "plan" || self.mirror {
            &self.plan
        } else {
            &self.build
        }
    }

    pub fn of_mut(&mut self, stage: &str) -> &mut Vec<Step> {
        if stage == "plan" {
            &mut self.plan
        } else {
            &mut self.build
        }
    }

    fn json(&self) -> Value {
        let texts = |steps: &[Step]| steps.iter().map(Step::text).collect::<Vec<_>>();
        let mut out = json!({
            "order_version": ORDER_VERSION,
            "plan": texts(&self.plan),
            "build": texts(&self.build),
            "mirror": self.mirror,
            "gate_fallback": self.gate_fallback,
        });
        if let Some(step) = self.pinned {
            if let Some(map) = out.as_object_mut() {
                map.insert("pinned".into(), Value::String(step.text()));
            }
        }
        out
    }

    pub fn of_text(text: Option<&str>) -> (Orders, Option<String>) {
        let Some(text) = text else {
            return (Self::defaults(), None);
        };
        let bad = |why: String| (Self::defaults(), Some(format!("state/{FILE}: {why}")));
        let all: Value = match serde_json::from_str(text) {
            Ok(all) => all,
            Err(e) => return bad(format!("does not parse: {e}")),
        };
        let order = |key: &str| -> Result<Vec<Step>, Error> {
            let list = all
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Unread(format!("{key} is not a list")))?;
            list.iter()
                .map(|v| {
                    v.as_str()
                        .and_then(Step::parse)
                        .ok_or_else(|| Error::Unread(format!("{key} step {v} is not a step")))
                })
                .collect()
        };
        let pinned = match all.get("pinned").filter(|v| !v.is_null()) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .and_then(Step::parse)
                .map(Some)
                .ok_or_else(|| Error::Unread(format!("pinned {v} is not a step"))),
        };
        match (order("plan"), order("build"), pinned) {
            (Ok(plan), Ok(build), Ok(pinned)) => {
                let mirror = all.get("mirror").and_then(Value::as_bool).unwrap_or(true);
                let gate_fallback = all
                    .get("gate_fallback")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                (
                    Orders {
                        plan,
                        build,
                        mirror,
                        gate_fallback,
                        pinned,
                    },
                    None,
                )
            }
            (Err(why), _, _) | (_, Err(why), _) | (_, _, Err(why)) => bad(why.to_string()),
        }
    }

    pub fn read(state: &Path) -> (Orders, Option<String>) {
        Self::of_text(std::fs::read_to_string(state.join(FILE)).ok().as_deref())
    }

    pub fn write(&self, state: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.json()).unwrap_or_default() + "\n";
        crate::cmds::files::put_beside(&state.join(FILE), &text)
            .map_err(|why| std::io::Error::other(why.to_string()))
    }
}

impl Default for Orders {
    fn default() -> Self {
        Self::defaults()
    }
}

fn move_to_six(state: &Path) {
    let Some(all) = std::fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return;
    };
    if all.get("order_version").and_then(Value::as_u64) == Some(ORDER_VERSION) {
        return;
    }
    let _ = Orders::defaults().write(state);
}

fn equal_of_file(state: &Path) -> Vec<EqualPair> {
    std::fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map_or_else(default_equal, |all| saved_equal(&all))
}

const STALE_FILES: [&str; 10] = [
    "antigravity-key",
    "antigravity-key-until",
    "antigravity-key-why",
    "antigravity-key-misses",
    "antigravity-until",
    "antigravity-argon-until",
    "antigravity-flash-until",
    "antigravity-gemini-until",
    "antigravity-gemini-misses",
    "antigravity-gemini-said",
];

fn remove_stale(state: &Path) {
    for name in STALE_FILES {
        let _ = std::fs::remove_file(state.join(name));
    }
}

pub fn first_start(state: &Path) {
    remove_stale(state);
    super::settings::move_tables(state, &equal_of_file(state));
    if state.join(FILE).exists() {
        move_to_six(state);
        return;
    }
    let sessions = state.join("sessions.json");
    if let Some(Value::Object(mut all)) = std::fs::read_to_string(&sessions)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        let mut changed = false;
        for (key, one) in &mut all {
            let keeps = matches!(key.as_str(), "docsweep" | "docsfull" | "triage");
            if let Some(one) = one.as_object_mut().filter(|o| {
                !keeps && o.get("source").and_then(Value::as_str) == Some("antigravity")
            }) {
                one.remove("source");
                changed = true;
            }
        }
        if changed {
            let _ = crate::cmds::files::put_beside(
                &sessions,
                &(crate::cmds::files::pretty(&Value::Object(all)) + "\n"),
            );
        }
    }
    let _ = Orders::defaults().write(state);
}
