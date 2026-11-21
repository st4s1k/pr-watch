// The Sources table (state/sources.json; specs/session-settings.md): the Plan order and the Build order, the steps a session
// tries one after the other, as the devboard writes them and the runners read them (the maintainer, 2026-11-14: "I want to be
// able to switch both of those, to keep them on, but the fallback still would work"). A missing file is today's orders; a bad
// file is today's orders and its reason, drawn red on the card.
use super::agy::AgyCatalog;
use crate::session::pool::Pool;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "sources.json";
const CLAUDE: &str = "claude"; // the row's own Claude model on agy
const NEON: &str = "gemini-4-neon";
const DEFAULT_EXCLUDED_AGY: [&str; 2] = ["gemini-4-argon", "gemini-4-hydrogen"];
pub const SOURCE_KEYS: [&str; 3] = ["api", "antigravity", "subscription"];

/// One step of an order: where a session tries to run
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Step {
    Api,
    /// agy with a model: "claude" is the row's own Claude model, any other value is agy's model id
    Agy(String),
    Subscription,
}

impl Step {
    pub fn claude() -> Step {
        Step::Agy(CLAUDE.into())
    }

    /// Its text in the file: "api", "antigravity claude", "antigravity gemini-4-neon", "subscription"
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
            other => other.strip_prefix("antigravity ").map(str::trim).filter(|m| !m.is_empty()).map(|m| Step::Agy(m.into())),
        }
    }

    /// The Antigravity quota group it draws on: Claude and GPT for "claude", claude-* and gpt-*; Gemini for non-Argon
    /// gemini-* models; none for Argon, gemini-pro-orchestrator-g1-pro, API credit and subscription
    pub fn pool(&self) -> Option<Pool> {
        let Step::Agy(model) = self else { return None };
        if model == CLAUDE || model.starts_with("claude-") || model.starts_with("gpt-") {
            Some(Pool::Claude)
        } else if model.starts_with("gemini-") && !model.contains("argon") && model != "gemini-pro-orchestrator-g1-pro" {
            Some(Pool::Gemini)
        } else {
            None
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

    /// A session may try it: the credit, the subscription and "claude" always; an Antigravity model when agy lists it, and every
    /// model while agy's list was not read (the stored names stay)
    pub fn listed(&self, cat: &AgyCatalog) -> bool {
        match self {
            Step::Agy(model) if model != CLAUDE => cat.why_fallback.is_some() || cat.name_of(model).is_some(),
            _ => true,
        }
    }

    /// Its words on the card: "API credit", "Antigravity Claude", "Antigravity <the name agy shows, else the id>", "Subscription"
    pub fn words(&self, cat: &AgyCatalog) -> String {
        match self {
            Step::Api => "API credit".into(),
            Step::Subscription => "Subscription".into(),
            Step::Agy(model) if model == CLAUDE => "Antigravity Claude".into(),
            Step::Agy(model) => format!("Antigravity {}", cat.name_of(model).unwrap_or(model)),
        }
    }
}

/// The Plan order, the Build order, and each source's excluded models
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Orders {
    pub plan: Vec<Step>,
    pub build: Vec<Step>,
    #[serde(default = "Orders::default_excluded")]
    pub excluded: BTreeMap<String, Vec<String>>,
}

impl Orders {
    /// The initial excluded models: Argon and Hydrogen on Antigravity (the maintainer, 2026-11-21)
    pub fn default_excluded() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([("antigravity".to_string(), DEFAULT_EXCLUDED_AGY.map(String::from).to_vec())])
    }

    /// Today's orders: Plan api, agy Claude, subscription; Build api, agy Claude, agy Neon, subscription
    pub fn defaults() -> Orders {
        Orders {
            plan: vec![Step::Api, Step::claude(), Step::Subscription],
            build: vec![Step::Api, Step::claude(), Step::Agy(NEON.into()), Step::Subscription],
            excluded: Self::default_excluded(),
        }
    }

    /// The order of a stage: "plan" the Plan order, any other the Build order
    pub fn of(&self, stage: &str) -> &[Step] {
        if stage == "plan" { &self.plan } else { &self.build }
    }

    /// The order of a stage to change: "plan" the Plan order, any other the Build order
    pub fn of_mut(&mut self, stage: &str) -> &mut Vec<Step> {
        if stage == "plan" { &mut self.plan } else { &mut self.build }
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
    pub fn excluded_for(excluded: &BTreeMap<String, Vec<String>>, source: &str, model: &str) -> bool {
        excluded.get(source).is_some_and(|list| list.iter().any(|m| m == model))
    }

    /// What the file holds
    fn json(&self) -> Value {
        let texts = |steps: &[Step]| steps.iter().map(Step::text).collect::<Vec<_>>();
        json!({"plan": texts(&self.plan), "build": texts(&self.build), "excluded": self.excluded})
    }

    /// Parses the optional `excluded` map; absent uses the seed, invalid returns an unread error
    fn parse_excluded(raw: Option<&Value>) -> Result<BTreeMap<String, Vec<String>>, Error> {
        let Some(raw) = raw else { return Ok(Self::default_excluded()) };
        let map = raw.as_object().ok_or_else(|| Error::Unread("excluded is not an object".into()))?;
        let mut out = BTreeMap::new();
        for (source, value) in map {
            if !SOURCE_KEYS.contains(&source.as_str()) {
                return Err(Error::Unread(format!("excluded source \"{source}\" is not a source")));
            }
            let list = value.as_array().ok_or_else(|| Error::Unread(format!("excluded.{source} is not a list")))?;
            let mut models = Vec::with_capacity(list.len());
            for item in list {
                let model = item
                    .as_str()
                    .filter(|m| !m.is_empty() && !m.chars().any(char::is_whitespace))
                    .ok_or_else(|| Error::Unread(format!("excluded.{source} model {item} is not a model")))?;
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
        let Some(text) = text else { return (Self::defaults(), None) };
        let bad = |why: String| (Self::defaults(), Some(format!("state/{FILE}: {why}")));
        let all: Value = match serde_json::from_str(text) {
            Ok(all) => all,
            Err(e) => return bad(format!("does not parse: {e}")),
        };
        let order = |key: &str| -> Result<Vec<Step>, Error> {
            let list = all.get(key).and_then(Value::as_array).ok_or_else(|| Error::Unread(format!("{key} is not a list")))?;
            list.iter()
                .map(|v| v.as_str().and_then(Step::parse).ok_or_else(|| Error::Unread(format!("{key} step {v} is not a step"))))
                .collect()
        };
        match (order("plan"), order("build"), Self::parse_excluded(all.get("excluded"))) {
            (Ok(plan), Ok(build), Ok(excluded)) => (Orders { plan, build, excluded }, None),
            (Err(why), _, _) | (_, Err(why), _) | (_, _, Err(why)) => bad(why.to_string()),
        }
    }

    /// The orders in `state`: the defaults when the file is not there or not right (and why)
    pub fn read(state: &Path) -> (Orders, Option<String>) {
        Self::of_text(std::fs::read_to_string(state.join(FILE)).ok().as_deref())
    }

    /// The orders written to `state`
    pub fn write(&self, state: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.json()).unwrap_or_default() + "\n";
        crate::cmds::files::put_beside(&state.join(FILE), &text).map_err(|why| std::io::Error::other(why.to_string()))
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
    if let Some(Value::Object(mut all)) = std::fs::read_to_string(&sessions).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        let mut changed = false;
        for (key, one) in all.iter_mut() {
            let keeps = matches!(key.as_str(), "docsweep" | "triage");
            if let Some(one) = one.as_object_mut().filter(|o| !keeps && o.get("source").and_then(Value::as_str) == Some("antigravity")) {
                one.remove("source");
                changed = true;
            }
        }
        if changed {
            let _ = crate::cmds::files::put_beside(&sessions, &(crate::cmds::files::pretty(&Value::Object(all)) + "\n"));
        }
    }
    let _ = Orders::defaults().write(state);
}
