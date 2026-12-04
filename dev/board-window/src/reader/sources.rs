use super::settings::SIZE_EFFORTS;
use crate::session::chain::Chain;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "sources.json";
const ORDER_VERSION: u64 = 2;
pub const NEON: &str = "gemini-4-neon";
const DEFAULT_EXCLUDED_AGY: [&str; 1] = ["gemini-4-hydrogen"];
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
pub const FREE_MODELS: [&str; 4] = ["sonnet", "opus", "fable", "haiku"];
pub const SOURCE_KEYS: [&str; 3] = ["api", "antigravity", "subscription"];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Subscription,
    Api,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Api,
    Agy(Pool, Way),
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
            Step::Subscription => "Subscription",
            Step::Api => "API credit",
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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct EqualSide {
    pub model: String,
    pub effort: String,
}

impl EqualSide {
    pub fn new(model: &str, effort: &str) -> EqualSide {
        EqualSide {
            model: model.to_string(),
            effort: effort.to_string(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct EqualRow {
    pub from: EqualSide,
    pub to: EqualSide,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Orders {
    pub plan: Vec<Step>,
    pub build: Vec<Step>,
    #[serde(default = "Orders::default_excluded")]
    pub excluded: BTreeMap<String, Vec<String>>,
    #[serde(default = "Orders::default_equal")]
    pub equal: Vec<EqualRow>,
}

impl Orders {
    pub fn default_excluded() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([(
            "antigravity".to_string(),
            DEFAULT_EXCLUDED_AGY.map(String::from).to_vec(),
        )])
    }

    pub fn default_equal() -> Vec<EqualRow> {
        DEFAULT_EQUAL
            .iter()
            .map(|(fm, fe, tm, te)| EqualRow {
                from: EqualSide::new(fm, fe),
                to: EqualSide::new(tm, te),
            })
            .collect()
    }

    pub fn free_level(&self) -> EqualSide {
        let named = |model: &str, effort: &str| {
            self.equal
                .iter()
                .flat_map(|row| [&row.from, &row.to])
                .any(|side| {
                    side.effort == effort
                        && (side.model == model || Chain::claude_alias(&side.model) == Some(model))
                })
        };
        FREE_MODELS
            .iter()
            .flat_map(|model| SIZE_EFFORTS.iter().map(move |effort| (*model, *effort)))
            .find(|(model, effort)| !named(model, effort))
            .map_or_else(
                || EqualSide::new("sonnet", "high"),
                |(model, effort)| EqualSide::new(model, effort),
            )
    }

    pub fn defaults() -> Orders {
        Orders {
            plan: Step::ALL.to_vec(),
            build: Step::ALL.to_vec(),
            excluded: Self::default_excluded(),
            equal: Self::default_equal(),
        }
    }

    pub fn of(&self, stage: &str) -> &[Step] {
        if stage == "plan" {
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

    pub fn excluded_of(&self, source: &str) -> &[String] {
        self.excluded.get(source).map_or(&[], Vec::as_slice)
    }

    pub fn is_excluded(&self, source: &str, model: &str) -> bool {
        Self::excluded_for(&self.excluded, source, model)
    }

    pub fn excluded_for(
        excluded: &BTreeMap<String, Vec<String>>,
        source: &str,
        model: &str,
    ) -> bool {
        excluded
            .get(source)
            .is_some_and(|list| list.iter().any(|m| m == model))
    }

    fn json(&self) -> Value {
        let texts = |steps: &[Step]| steps.iter().map(Step::text).collect::<Vec<_>>();
        json!({"order_version": ORDER_VERSION, "plan": texts(&self.plan), "build": texts(&self.build), "excluded": self.excluded, "equal": self.equal})
    }

    fn parse_side(
        row: &serde_json::Map<String, Value>,
        side: &str,
        idx: usize,
    ) -> Result<EqualSide, Error> {
        let obj = row
            .get(side)
            .and_then(Value::as_object)
            .ok_or_else(|| Error::Unread(format!("equal[{idx}].{side} is not an object")))?;
        let word = |key: &str| -> Result<String, Error> {
            obj.get(key)
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty() && !v.chars().any(char::is_whitespace))
                .map(String::from)
                .ok_or_else(|| Error::Unread(format!("equal[{idx}].{side}.{key} is not a word")))
        };
        Ok(EqualSide {
            model: word("model")?,
            effort: word("effort")?,
        })
    }

    fn parse_equal(raw: Option<&Value>) -> Result<Vec<EqualRow>, Error> {
        let Some(raw) = raw else {
            return Ok(Self::default_equal());
        };
        let list = raw
            .as_array()
            .ok_or_else(|| Error::Unread("equal is not a list".into()))?;
        let mut out = Vec::with_capacity(list.len());
        for (i, item) in list.iter().enumerate() {
            let idx = i + 1;
            let row = item
                .as_object()
                .ok_or_else(|| Error::Unread(format!("equal[{idx}] is not an object")))?;
            out.push(EqualRow {
                from: Self::parse_side(row, "from", idx)?,
                to: Self::parse_side(row, "to", idx)?,
            });
        }
        Ok(out)
    }

    fn parse_excluded(raw: Option<&Value>) -> Result<BTreeMap<String, Vec<String>>, Error> {
        let Some(raw) = raw else {
            return Ok(Self::default_excluded());
        };
        let map = raw
            .as_object()
            .ok_or_else(|| Error::Unread("excluded is not an object".into()))?;
        let mut out = BTreeMap::new();
        for (source, value) in map {
            if !SOURCE_KEYS.contains(&source.as_str()) {
                return Err(Error::Unread(format!(
                    "excluded source \"{source}\" is not a source"
                )));
            }
            let list = value
                .as_array()
                .ok_or_else(|| Error::Unread(format!("excluded.{source} is not a list")))?;
            let mut models = Vec::with_capacity(list.len());
            for item in list {
                let model = item
                    .as_str()
                    .filter(|m| !m.is_empty() && !m.chars().any(char::is_whitespace))
                    .ok_or_else(|| {
                        Error::Unread(format!("excluded.{source} model {item} is not a model"))
                    })?;
                models.push(model.to_string());
            }
            if !models.is_empty() {
                out.insert(source.clone(), models);
            }
        }
        Ok(out)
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
        match (
            order("plan"),
            order("build"),
            Self::parse_excluded(all.get("excluded")),
            Self::parse_equal(all.get("equal")),
        ) {
            (Ok(plan), Ok(build), Ok(excluded), Ok(equal)) => (
                Orders {
                    plan,
                    build,
                    excluded,
                    equal,
                },
                None,
            ),
            (Err(why), _, _, _)
            | (_, Err(why), _, _)
            | (_, _, Err(why), _)
            | (_, _, _, Err(why)) => bad(why.to_string()),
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
    let (Ok(excluded), Ok(equal)) = (
        Orders::parse_excluded(all.get("excluded")),
        Orders::parse_equal(all.get("equal")),
    ) else {
        return;
    };
    let moved = Orders {
        excluded,
        equal,
        ..Orders::defaults()
    };
    let _ = moved.write(state);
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
        for (key, one) in all.iter_mut() {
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
