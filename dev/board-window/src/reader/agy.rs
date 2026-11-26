// Antigravity's models and each model's efforts, for the jobs' Model and Effort pickers and the runner's `--effort`. The
// list comes from agy's ACP server (`agy acp`, JSON-RPC a line on stdin and stdout), never from the text of `agy models`
// (the maintainer, 2026-11-08: "can't do this, cause it is not deterministic, I don't want to parse volatile strings"), so
// a new model shows with no code change (the maintainer, 2026-11-06: "not hardcode ... what if google releases a cool
// coding model"). `session/new` gives the models and `session/set_config_option` each model's efforts; no prompt is
// sent, so a read costs no quota. The read is kept in state/agy-models.json; `FALLBACK` is the last resort when there is
// none, and the pickers say so. Types first (the maintainer, 2026-11-08: "how can you TDD without structs and traits?"):
// `AgyCatalog::read` takes an `AgyConfig`, the real `AcpConfig` or a test's `RecordedConfig`.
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

pub const NO_KEY: &str = "agy acp: no Gemini key read from the keychain, agy not started";
/// The cache, in state/
pub const FILE: &str = "agy-models.json";
/// The whole live read is stopped after this
pub const LIMIT: Duration = Duration::from_secs(8);
/// A kept read is good this long (seconds)
const FRESH: i64 = 24 * 3600;
/// A failed read is tried again after this (seconds)
const AGAIN: i64 = 300;

/// The list for when agy cannot be asked and nothing is kept: value, name, whether it takes an effort. The only list in code
const FALLBACK: [(&str, &str, bool); 2] = [
    ("gemini-4-argon", "Gemini 4 Argon", true),
    ("gemini-3.8-flash", "Gemini 3.8 Flash", true),
];
const FALLBACK_EFFORTS: [&str; 3] = ["low", "medium", "high"];

/// One model agy offers: the value it is picked by, the name agy shows, and its efforts as agy names them (text, not an
/// enum: a new level must show too). No efforts: the model takes none
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgyModel {
    pub value: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// Every model agy offers, in agy's order; `why_fallback`: why this is the list in code and not agy's
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgyCatalog {
    models: Vec<AgyModel>,
    pub why_fallback: Option<String>,
}

/// Before any read: the fallback list
impl Default for AgyCatalog {
    fn default() -> Self {
        AgyCatalog::fallback("it was not read yet")
    }
}

impl AgyCatalog {
    /// The list in code, with why agy's own is not here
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
        }
    }

    fn model(&self, value: &str) -> Option<&AgyModel> {
        self.models.iter().find(|m| m.value == value)
    }

    /// That model's efforts (none in the list: it takes no effort); None for a model agy does not list
    pub fn efforts_of(&self, value: &str) -> Option<&[String]> {
        self.model(value).map(|m| m.efforts.as_slice())
    }

    pub fn has_effort(&self, value: &str, effort: &str) -> bool {
        self.efforts_of(value)
            .is_some_and(|efforts| efforts.iter().any(|e| e == effort))
    }

    /// The name agy shows for that value
    pub fn name_of(&self, value: &str) -> Option<&str> {
        self.model(value).map(|m| m.name.as_str())
    }

    /// The value a name picks
    pub fn value_of(&self, name: &str) -> Option<&str> {
        self.models
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.value.as_str())
    }

    /// Every model's name, in agy's order
    pub fn names(&self) -> Vec<String> {
        self.models.iter().map(|m| m.name.clone()).collect()
    }

    /// Every model's name whose value is not in `excluded`, in agy's order
    pub fn names_without(&self, excluded: &[String]) -> Vec<String> {
        self.models
            .iter()
            .filter(|m| !excluded.iter().any(|x| x == &m.value))
            .map(|m| m.name.clone())
            .collect()
    }

    /// The list from agy: the models asked once, then each model's efforts, each value once; only the Gemini models a key offers
    pub fn read(config: &mut impl AgyConfig) -> Result<AgyCatalog, Error> {
        let mut models: Vec<AgyModel> = vec![];
        for (value, name) in config.options(None)?.models {
            if !Agy::offered(&value) || models.iter().any(|m| m.value == value) {
                continue;
            }
            let efforts = config.options(Some(&value))?.efforts.unwrap_or_default();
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
        })
    }
}

/// What one reply of agy's ACP server offers: the models (value, name), and the efforts of the model picked now (None:
/// it takes none)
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

/// The (value, name) of each option of a select entry; a group's options count as its own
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
    /// From a `session/new` or `session/set_config_option` reply: `result.configOptions`, its entry `model` and its entry
    /// `thought_level`. A reply with an error, or with no configOptions, is why not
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

/// Where the options come from: agy's ACP server, or a test's saved replies. `None`: a new session's options; a model:
/// the options once that model is picked
pub trait AgyConfig {
    fn options(&mut self, model: Option<&str>) -> Result<ConfigOptions, Error>;
}

/// Saved replies, for the tests: the `session/new` reply, and the `session/set_config_option` reply of some models (any
/// other model answers as the new session did). `asked`: what it was asked, in order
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

/// `agy acp`, running: asked a line at a time, each answer found by its id. It is ended when dropped, also after a
/// failure: agy does not exit by itself (checked 2026-11-12)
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
    /// Starts `call` (the real one: `agy acp`) in `dir`, says hello and signs in with `key`; `limit` is for the whole read
    pub fn start(
        call: &[String],
        dir: &Path,
        limit: Duration,
        key: &str,
    ) -> Result<AcpConfig, Error> {
        if key.is_empty() {
            return Err(Error::Failed(NO_KEY.into()));
        }
        let (program, args) = call
            .split_first()
            .ok_or_else(|| Error::Failed("agy acp: no command".into()))?;
        let mut run = Command::new(program);
        run.args(args)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env("GEMINI_API_KEY", key);
        let mut child = run.spawn().at("agy acp")?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            // its lines go to the channel until it ends or nobody listens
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
            json!({"protocolVersion": 1, "clientCapabilities": {}}),
        )?;
        let signed = config.ask("authenticate", json!({"methodId": "gemini-api-key"}))?;
        if let Some(why) = error_of(&signed) {
            return Err(Error::Failed(format!("agy acp: authenticate: {why}")));
        }
        Ok(config)
    }

    /// One request and its reply: lines with another id (a note, another answer) are passed over
    fn ask(&mut self, method: &str, params: Value) -> Result<Value, Error> {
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
                let reply = self.ask("session/new", json!({"cwd": self.cwd, "mcpServers": []}))?;
                self.session = reply
                    .pointer("/result/sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                reply
            }
            Some(value) => self.ask(
                "session/set_config_option",
                json!({"sessionId": self.session, "configId": "model", "value": value}),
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

/// agy's program: ~/.local/bin/agy when it is there (a tmux session or the app may lack that folder on its PATH)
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

/// The list read from agy now, run in `dir` (a folder of no repo); agy is ended after it
pub fn read_live(dir: &Path) -> Result<AgyCatalog, Error> {
    AgyCatalog::read(&mut AcpConfig::start(
        &[agy_program(), "acp".to_string()],
        dir,
        LIMIT,
        &key().unwrap_or_default(),
    )?)
}

pub fn key() -> Option<String> {
    Some(Keychain::read(Keychain::GEMINI_KEY)).filter(|key| !key.is_empty())
}

/// state/agy-models.json as kept: when it was read (seconds since 1970), why the last read failed ("" when it did not),
/// and the models of the last read that worked
#[derive(Serialize, Deserialize, Default)]
struct Cache {
    #[serde(default)]
    at: i64,
    #[serde(default)]
    err: String,
    #[serde(default)]
    models: Vec<AgyModel>,
}

fn cache_in(state: &Path) -> Option<Cache> {
    serde_json::from_str(&std::fs::read_to_string(state.join(FILE)).ok()?).ok()
}

/// The list from the cache's text; the fallback list, with why, when there is no file, it does not parse or it holds no model
pub fn cached(text: Option<&str>) -> AgyCatalog {
    let Some(text) = text else {
        return AgyCatalog::fallback(&format!("state/{FILE} is not there yet"));
    };
    match serde_json::from_str::<Cache>(text) {
        Err(e) => AgyCatalog::fallback(&format!("state/{FILE} does not parse: {e}")),
        Ok(cache) => {
            let models: Vec<AgyModel> = cache
                .models
                .into_iter()
                .filter(|m| Agy::offered(&m.value))
                .collect();
            if models.is_empty() {
                return AgyCatalog::fallback(if cache.err.is_empty() {
                    "agy lists no model"
                } else {
                    &cache.err
                });
            }
            AgyCatalog {
                models,
                why_fallback: None,
            }
        }
    }
}

pub fn no_key(text: Option<&str>) -> bool {
    text.and_then(|text| serde_json::from_str::<Cache>(text).ok())
        .is_some_and(|cache| cache.err == NO_KEY)
}

/// Whether the list is read again at `now`: no cache, one older than a day, or a failed read older than 5 min
pub fn stale(state: &Path, now: i64) -> bool {
    match cache_in(state) {
        None => true,
        Some(cache) => now - cache.at > if cache.err.is_empty() { FRESH } else { AGAIN },
    }
}

/// A read kept in the cache with its time; one that failed keeps the old models and says why
pub fn keep_read(tools: &Path, got: Result<AgyCatalog, Error>, now: i64) {
    let cache = match got {
        Ok(catalog) => Cache {
            at: now,
            err: String::new(),
            models: catalog.models,
        },
        Err(why) => Cache {
            at: now,
            err: why.to_string(),
            models: cache_in(&DevHome::of(tools).join("state"))
                .map(|old| old.models)
                .unwrap_or_default(),
        },
    };
    crate::slow::keep(tools, FILE, &json!(cache).to_string());
}

/// The cache marked old, so the next look reads agy again (a job's Source was set to Antigravity); its models stay till then
pub fn mark_stale(state: &Path) {
    if let Some(cache) = cache_in(state) {
        let _ = put_beside(
            &state.join(FILE),
            &json!(Cache { at: 0, ..cache }).to_string(),
        );
    }
}
