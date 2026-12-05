use super::sources::{Pool, Step, Way};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::put_beside;
use crate::error::IoAt;
use crate::session::agy::Agy;
use crate::session::keychain::Keychain;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const FILE: &str = "agy-models.json";
pub const AGY_TAKES_CLAUDE_KEY: bool = false;
pub const LIMIT: Duration = Duration::from_secs(8);
const FRESH: i64 = 24 * 3600;
const AGAIN: i64 = 300;

const FALLBACK: [(&str, &str, bool); 4] = [
    ("claude-sonnet-5-5", "Claude Sonnet 5.5", true),
    ("claude-opus-5-5", "Claude Opus 5.5", true),
    ("gemini-4-argon", "Gemini 4 Argon", true),
    ("gemini-3.8-flash", "Gemini 3.8 Flash", true),
];
const FALLBACK_EFFORTS: [&str; 3] = ["low", "medium", "high"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgyModel {
    pub value: String,
    pub name: String,
    pub efforts: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub gemini: bool,
    pub claude: bool,
}

impl Keys {
    pub const ALL: Keys = Keys {
        gemini: true,
        claude: true,
    };

    pub fn in_keychain() -> Keys {
        let held = |service: &str| !Keychain::read(service).is_empty();
        Keys {
            gemini: held(Keychain::GEMINI_KEY),
            claude: held(Keychain::AGY_CLAUDE_KEY),
        }
    }

    pub fn holds(&self, step: &Step) -> bool {
        match step {
            Step::Agy(Pool::Gemini, Way::Api) => self.gemini,
            Step::Agy(Pool::Claude, Way::Api) => AGY_TAKES_CLAUDE_KEY && self.claude,
            _ => true,
        }
    }

    pub fn shown_missing(&self, step: &Step) -> bool {
        match step {
            Step::Agy(Pool::Gemini, Way::Api) => !self.gemini,
            Step::Agy(Pool::Claude, Way::Api) => !self.claude,
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgyCatalog {
    models: Vec<AgyModel>,
    pub why_fallback: Option<String>,
    #[serde(default)]
    pub keys: Keys,
}

impl Default for AgyCatalog {
    fn default() -> Self {
        AgyCatalog::fallback("it was not read yet")
    }
}

impl AgyCatalog {
    pub fn fallback(why: &str) -> AgyCatalog {
        let efforts = |takes: bool| {
            if takes {
                FALLBACK_EFFORTS.map(String::from).to_vec()
            } else {
                vec![]
            }
        };
        let models = FALLBACK.iter().map(|(value, name, takes)| AgyModel {
            value: (*value).into(),
            name: (*name).into(),
            efforts: efforts(*takes),
        });
        AgyCatalog {
            models: models.collect(),
            why_fallback: Some(why.to_string()),
            keys: Keys::default(),
        }
    }

    pub fn lists(&self, model: &str) -> bool {
        Agy::offered(model) && (self.why_fallback.is_some() || self.name_of(model).is_some())
    }

    pub fn of_pool(&self, pool: Pool) -> impl Iterator<Item = &AgyModel> {
        self.models
            .iter()
            .filter(move |m| m.value.starts_with(pool.prefix()))
    }

    pub fn names_of(&self, pool: Pool) -> Vec<String> {
        self.of_pool(pool).map(|m| m.name.clone()).collect()
    }

    fn model(&self, value: &str) -> Option<&AgyModel> {
        self.models.iter().find(|m| m.value == value)
    }

    pub fn efforts_of(&self, value: &str) -> Option<&[String]> {
        self.model(value).map(|m| m.efforts.as_slice())
    }

    pub fn has_effort(&self, value: &str, effort: &str) -> bool {
        self.efforts_of(value)
            .is_some_and(|efforts| efforts.iter().any(|e| e == effort))
    }

    pub fn name_of(&self, value: &str) -> Option<&str> {
        self.model(value).map(|m| m.name.as_str())
    }

    pub fn value_of(&self, name: &str) -> Option<&str> {
        self.models
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.value.as_str())
    }

    pub fn names(&self) -> Vec<String> {
        self.models.iter().map(|m| m.name.clone()).collect()
    }

    pub fn names_of_without(&self, pool: Pool, excluded: &[String]) -> Vec<String> {
        self.of_pool(pool)
            .filter(|m| !excluded.iter().any(|x| x == &m.value))
            .map(|m| m.name.clone())
            .collect()
    }

    pub fn names_without(&self, excluded: &[String]) -> Vec<String> {
        self.models
            .iter()
            .filter(|m| !excluded.iter().any(|x| x == &m.value))
            .map(|m| m.name.clone())
            .collect()
    }

    pub fn read(config: &mut impl AgyConfig) -> Result<AgyCatalog, Error> {
        let mut models: Vec<AgyModel> = vec![];
        for (value, name) in config.options(None)?.models {
            if !Agy::offered(&value) || models.iter().any(|m| m.value == value) {
                continue;
            }
            let efforts = match Agy::orchestrator(&value) {
                Some(o) => o.efforts.iter().map(|e| (*e).to_string()).collect(),
                None => config.options(Some(&value))?.efforts.unwrap_or_default(),
            };
            models.push(AgyModel {
                value,
                name,
                efforts,
            });
        }
        if models.is_empty() {
            return Err(Error::Unread("agy lists no model".into()));
        }
        Ok(AgyCatalog {
            models,
            why_fallback: None,
            keys: Keys::default(),
        })
    }

    /// `agy models` lists a model once per effort, as `gemini-4-neon-high  Gemini 4 Neon (High)`.
    /// Those lines fold into one model with its efforts, the shape the order list's cells name
    /// and `--model <model> --effort <effort>` takes.
    pub fn from_models(output: &str) -> Result<AgyCatalog, Error> {
        let mut models: Vec<AgyModel> = vec![];
        for line in output.lines() {
            let line = line.trim();
            let Some((listed, rest)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            let (value, effort) = Self::split_effort(listed);
            let name = Self::without_effort(rest.trim(), effort);
            if name.is_empty() || !Agy::offered(value) {
                continue;
            }
            if let Some(model) = models.iter_mut().find(|m| m.value == value) {
                let new = effort.filter(|e| !model.efforts.iter().any(|known| known == e));
                model.efforts.extend(new.map(str::to_string));
                continue;
            }
            let efforts = Agy::orchestrator(value).map_or_else(
                || effort.map(|e| vec![e.to_string()]).unwrap_or_default(),
                |o| o.efforts.iter().map(|e| (*e).to_string()).collect(),
            );
            models.push(AgyModel {
                value: value.to_string(),
                name: name.to_string(),
                efforts,
            });
        }
        for model in &mut models {
            model
                .efforts
                .sort_by_key(|e| EFFORTS.iter().position(|known| known == e));
        }
        if models.is_empty() {
            let why = output
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("");
            if why.is_empty() {
                return Err(Error::Unread("agy lists no model".into()));
            }
            return Err(Error::Failed(format!("agy models: {why}")));
        }
        Ok(AgyCatalog {
            models,
            why_fallback: None,
            keys: Keys::default(),
        })
    }

    fn split_effort(listed: &str) -> (&str, Option<&str>) {
        match listed.rsplit_once('-') {
            Some((model, effort)) if EFFORTS.contains(&effort) => (model, Some(effort)),
            _ => (listed, None),
        }
    }

    fn without_effort<'a>(name: &'a str, effort: Option<&str>) -> &'a str {
        match (
            effort,
            name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")),
        ) {
            (Some(_), Some((model, _))) => model.trim(),
            _ => name,
        }
    }
}

const EFFORTS: [&str; 4] = ["low", "medium", "high", "xhigh"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigOptions {
    pub models: Vec<(String, String)>,
    pub efforts: Option<Vec<String>>,
}

fn error_of(reply: &Value) -> Option<String> {
    let error = reply.get("error")?;
    let message = error.get("message").and_then(Value::as_str);
    Some(message.map_or_else(|| error.to_string(), String::from))
}

fn options_of(entry: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    for option in entry
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match option.get("value").and_then(Value::as_str) {
            Some(value) => out.push((
                value.to_string(),
                option
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(value)
                    .to_string(),
            )),
            None => out.extend(options_of(option)),
        }
    }
    out
}

impl ConfigOptions {
    pub fn from_reply(reply: &Value) -> Result<ConfigOptions, Error> {
        if let Some(why) = error_of(reply) {
            return Err(Error::Failed(format!("agy acp: {why}")));
        }
        let entries = reply
            .pointer("/result/configOptions")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::Failed("agy acp: a reply with no configOptions".into()))?;
        let entry = |id: &str| {
            entries
                .iter()
                .find(|e| e.get("id").and_then(Value::as_str) == Some(id))
        };
        Ok(ConfigOptions {
            models: entry("model").map(options_of).unwrap_or_default(),
            efforts: entry("thought_level")
                .map(|e| options_of(e).into_iter().map(|(value, _)| value).collect()),
        })
    }
}

pub trait AgyConfig {
    fn options(&mut self, model: Option<&str>) -> Result<ConfigOptions, Error>;
}

pub struct RecordedConfig {
    new: Value,
    sets: Vec<(String, Value)>,
    pub asked: Vec<Option<String>>,
}

impl RecordedConfig {
    pub fn new(new: Value, sets: &[(&str, Value)]) -> RecordedConfig {
        RecordedConfig {
            new,
            sets: sets
                .iter()
                .map(|(model, reply)| ((*model).to_string(), reply.clone()))
                .collect(),
            asked: vec![],
        }
    }
}

impl AgyConfig for RecordedConfig {
    fn options(&mut self, model: Option<&str>) -> Result<ConfigOptions, Error> {
        self.asked.push(model.map(String::from));
        let saved = self
            .sets
            .iter()
            .find(|(m, _)| Some(m.as_str()) == model)
            .map(|(_, reply)| reply);
        ConfigOptions::from_reply(saved.unwrap_or(&self.new))
    }
}

pub struct AcpConfig {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    cwd: String,
    session: String,
    asked: u64,
    limit: Duration,
    end: Instant,
}

impl AcpConfig {
    pub fn start(call: &[String], dir: &Path, limit: Duration) -> Result<AcpConfig, Error> {
        let (program, args) = call
            .split_first()
            .ok_or_else(|| Error::Failed("agy acp: no command".into()))?;
        let mut run = Command::new(program);
        run.args(args)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = run.spawn().at("agy acp")?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in stdout
                .into_iter()
                .flat_map(|out| BufReader::new(out).lines())
                .map_while(Result::ok)
            {
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        let mut config = AcpConfig {
            child,
            stdin: stdin.ok_or_else(|| Error::Failed("agy acp: no stdin".into()))?,
            lines,
            cwd: dir.display().to_string(),
            session: String::new(),
            asked: 0,
            limit,
            end: Instant::now() + limit,
        };
        config.ask(
            "initialize",
            &json!({"protocolVersion": 1, "clientCapabilities": {}}),
        )?;
        Ok(config)
    }

    fn ask(&mut self, method: &str, params: &Value) -> Result<Value, Error> {
        self.asked += 1;
        let request =
            json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params});
        writeln!(self.stdin, "{request}")
            .and_then(|()| self.stdin.flush())
            .at(format!("agy acp: {method}"))?;
        loop {
            let left = self.end.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).map_err(|why| match why {
                RecvTimeoutError::Timeout => Error::Failed(format!(
                    "agy acp: {method}: no answer in {} s",
                    self.limit.as_secs()
                )),
                RecvTimeoutError::Disconnected => {
                    Error::Failed(format!("agy acp: {method}: it ended with no answer"))
                }
            })?;
            let reply = serde_json::from_str::<Value>(&line).unwrap_or(Value::Null);
            if reply.get("id").and_then(Value::as_u64) == Some(self.asked) {
                return Ok(reply);
            }
        }
    }
}

impl AgyConfig for AcpConfig {
    fn options(&mut self, model: Option<&str>) -> Result<ConfigOptions, Error> {
        let reply = match model {
            None => {
                let reply = self.ask("session/new", &json!({"cwd": self.cwd, "mcpServers": []}))?;
                self.session = reply
                    .pointer("/result/sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                reply
            }
            Some(value) => self.ask(
                "session/set_config_option",
                &json!({"sessionId": self.session, "configId": "model", "value": value}),
            )?,
        };
        ConfigOptions::from_reply(&reply)
    }
}

impl Drop for AcpConfig {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn agy_program() -> String {
    let own = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".local/bin/agy");
    if own.exists() {
        own.display().to_string()
    } else {
        "agy".to_string()
    }
}

pub fn read_live(dir: &Path) -> Result<AgyCatalog, Error> {
    let output = Command::new(agy_program())
        .arg("models")
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .at("agy models")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let why = stderr
            .lines()
            .chain(stdout.lines())
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("it failed");
        return Err(Error::Failed(format!("agy models: {why}")));
    }
    let mut list = AgyCatalog::from_models(&stdout)?;
    list.keys = Keys::in_keychain();
    Ok(list)
}

pub fn key() -> Option<String> {
    Some(Keychain::read(Keychain::GEMINI_KEY)).filter(|key| !key.is_empty())
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    #[serde(default)]
    at: i64,
    #[serde(default)]
    err: String,
    #[serde(default)]
    models: Vec<AgyModel>,
    #[serde(default)]
    keys: Keys,
}

fn cache_in(state: &Path) -> Option<Cache> {
    serde_json::from_str(&std::fs::read_to_string(state.join(FILE)).ok()?).ok()
}

pub fn cached(text: Option<&str>) -> AgyCatalog {
    let Some(text) = text else {
        return AgyCatalog::fallback(&format!("state/{FILE} is not there yet"));
    };
    match serde_json::from_str::<Cache>(text) {
        Err(e) => AgyCatalog::fallback(&format!("state/{FILE} does not parse: {e}")),
        Ok(cache) => {
            let keys = cache.keys;
            let models: Vec<AgyModel> = cache
                .models
                .into_iter()
                .filter(|m| Agy::offered(&m.value))
                .collect();
            if models.is_empty() {
                return AgyCatalog {
                    keys,
                    ..AgyCatalog::fallback(if cache.err.is_empty() {
                        "agy lists no model"
                    } else {
                        &cache.err
                    })
                };
            }
            AgyCatalog {
                models,
                why_fallback: None,
                keys,
            }
        }
    }
}

pub fn stale(state: &Path, now: i64) -> bool {
    match cache_in(state) {
        None => true,
        Some(cache) => now - cache.at > if cache.err.is_empty() { FRESH } else { AGAIN },
    }
}

pub fn keep_read(tools: &Path, got: Result<AgyCatalog, Error>, now: i64) {
    let cache = match got {
        Ok(catalog) => Cache {
            at: now,
            err: String::new(),
            models: catalog.models,
            keys: catalog.keys,
        },
        Err(why) => {
            let old = cache_in(&DevHome::of(tools).join("state")).unwrap_or_default();
            Cache {
                at: now,
                err: why.to_string(),
                models: old.models,
                keys: old.keys,
            }
        }
    };
    crate::slow::keep(tools, FILE, &json!(cache).to_string());
}

pub fn mark_stale(state: &Path) {
    if let Some(cache) = cache_in(state) {
        let _ = put_beside(
            &state.join(FILE),
            &json!(Cache { at: 0, ..cache }).to_string(),
        );
    }
}
