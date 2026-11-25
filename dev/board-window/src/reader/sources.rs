// The Sources table (state/sources.json; specs/session-settings.md): the Plan order and the Build order, the steps a session
// tries one after the other, as the devboard writes them and the runners read them (the maintainer, 2026-11-14: "I want to be
// able to switch both of those, to keep them on, but the fallback still would work"). A missing file is today's orders; a bad
// file is today's orders and its reason, drawn red on the card.
use super::agy::AgyCatalog;
use super::settings::SIZE_EFFORTS;
use crate::session::agy::Agy;
use crate::session::chain::Chain;
use crate::session::pool::Pool;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "sources.json";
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

/// One step of an order: where a session tries to run
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Step {
    Api,
    /// agy with a model: agy's model id
    Agy(String),
    Subscription,
}

impl Step {
    /// Its text in the file: "api", "antigravity gemini-4-neon", "subscription"
    pub fn text(&self) -> String {
        match self {
            Step::Api => "api".into(),
            Step::Agy(model) => format!("antigravity {model}"),
            Step::Subscription => "subscription".into(),
        }
    }

    /// The step a file's text names
    pub fn parse(text: &str) -> Option<Step> {
        match text.trim() {
            "api" => Some(Step::Api),
            "subscription" => Some(Step::Subscription),
            other => other
                .strip_prefix("antigravity ")
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(|m| Step::Agy(m.into())),
        }
    }

    /// The Antigravity quota group it draws on: Argon for Argon (its own week), Gemini for the other Gemini models a key offers;
    /// none for any other model, the API credit and the subscription
    pub fn pool(&self) -> Option<Pool> {
        let Step::Agy(model) = self else { return None };
        if !Agy::offered(model) {
            None
        } else if model.contains("argon") {
            Some(Pool::Argon)
        } else {
            Some(Pool::Gemini)
        }
    }

    /// Its source word: "api", "antigravity" or "subscription"
    pub fn source(&self) -> &'static str {
        match self {
            Step::Api => "api",
            Step::Agy(_) => "antigravity",
            Step::Subscription => "subscription",
        }
    }

    /// A session may try it: the credit and the subscription always; an Antigravity model a key offers when agy lists it, and
    /// every such model while agy's list was not read (the stored names stay); a Claude or Orchestrator step of an old file never
    pub fn listed(&self, cat: &AgyCatalog) -> bool {
        match self {
            Step::Agy(model) => {
                Agy::offered(model) && (cat.why_fallback.is_some() || cat.name_of(model).is_some())
            }
            _ => true,
        }
    }

    /// Its words on the card: "API credit", "Antigravity <the name agy shows, else the id>", "Subscription"
    pub fn words(&self, cat: &AgyCatalog) -> String {
        match self {
            Step::Api => "API credit".into(),
            Step::Subscription => "Subscription".into(),
            Step::Agy(model) => format!("Antigravity {}", cat.name_of(model).unwrap_or(model)),
        }
    }
}

/// One side of an equal-levels row: a model id (or Claude alias) and its effort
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

/// One row of the Equal levels table: two model and effort pairs treated as equal on fallback
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct EqualRow {
    pub from: EqualSide,
    pub to: EqualSide,
}

/// The Plan order, the Build order, each source's excluded models, and the equal levels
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
    /// The initial excluded models: Hydrogen on Antigravity (the maintainer, 2026-11-21; Argon left the list on 2026-11-22)
    pub fn default_excluded() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([(
            "antigravity".to_string(),
            DEFAULT_EXCLUDED_AGY.map(String::from).to_vec(),
        )])
    }

    /// The initial equal-levels rows from the Artificial Analysis chart (the maintainer, 2026-11-21)
    pub fn default_equal() -> Vec<EqualRow> {
        DEFAULT_EQUAL
            .iter()
            .map(|(fm, fe, tm, te)| EqualRow {
                from: EqualSide::new(fm, fe),
                to: EqualSide::new(tm, te),
            })
            .collect()
    }

    /// A Claude model and effort no row names yet, for a new row: a row on a pair already named would never apply, since the
    /// first matching row wins. The first free pair of sonnet, opus, fable, haiku; all taken gives sonnet high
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

    /// Today's orders: Plan api, subscription; Build api, agy Neon, subscription
    pub fn defaults() -> Orders {
        Orders {
            plan: vec![Step::Api, Step::Subscription],
            build: vec![Step::Api, Step::Agy(NEON.into()), Step::Subscription],
            excluded: Self::default_excluded(),
            equal: Self::default_equal(),
        }
    }

    /// The order of a stage: "plan" the Plan order, any other the Build order
    pub fn of(&self, stage: &str) -> &[Step] {
        if stage == "plan" {
            &self.plan
        } else {
            &self.build
        }
    }

    /// The order of a stage to change: "plan" the Plan order, any other the Build order
    pub fn of_mut(&mut self, stage: &str) -> &mut Vec<Step> {
        if stage == "plan" {
            &mut self.plan
        } else {
            &mut self.build
        }
    }

    /// Excluded model ids for `source`
    pub fn excluded_of(&self, source: &str) -> &[String] {
        self.excluded.get(source).map_or(&[], Vec::as_slice)
    }

    /// Whether `model` is excluded on `source`
    pub fn is_excluded(&self, source: &str, model: &str) -> bool {
        Self::excluded_for(&self.excluded, source, model)
    }

    /// Whether `model` is excluded on `source` in `excluded`
    pub fn excluded_for(
        excluded: &BTreeMap<String, Vec<String>>,
        source: &str,
        model: &str,
    ) -> bool {
        excluded
            .get(source)
            .is_some_and(|list| list.iter().any(|m| m == model))
    }

    /// What the file holds
    fn json(&self) -> Value {
        let texts = |steps: &[Step]| steps.iter().map(Step::text).collect::<Vec<_>>();
        json!({"plan": texts(&self.plan), "build": texts(&self.build), "excluded": self.excluded, "equal": self.equal})
    }

    /// Parses one side (`from` or `to`) of an equal-levels row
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

    /// Parses the optional `equal` list; absent uses the seeds, an empty list stays empty, invalid returns an unread error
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

    /// Parses the optional `excluded` map; absent uses the seed, invalid returns an unread error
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

    /// The orders in a file's text: none (no file) is the defaults with no error; a text that cannot be read is the defaults and why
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

    /// The orders in `state`: the defaults when the file is not there or not right (and why)
    pub fn read(state: &Path) -> (Orders, Option<String>) {
        Self::of_text(std::fs::read_to_string(state.join(FILE)).ok().as_deref())
    }

    /// The orders written to `state`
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

/// The first start of the board: no sources.json yet, so it writes today's orders, and the runners' and the groom's, doctor's
/// and finder's old "source":"antigravity" goes from sessions.json so they read Order; the docs sweep and the triage keep theirs
/// (held to Antigravity on Flash; the maintainer, 2026-11-08)
pub fn first_start(state: &Path) {
    if state.join(FILE).exists() {
        return;
    }
    let sessions = state.join("sessions.json");
    if let Some(Value::Object(mut all)) = std::fs::read_to_string(&sessions)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        let mut changed = false;
        for (key, one) in all.iter_mut() {
            let keeps = matches!(key.as_str(), "docsweep" | "triage");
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
