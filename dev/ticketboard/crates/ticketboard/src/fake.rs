//! The reader's facts from the plugin's own fixture (dev/ticketboard/ticketboard/tests/fixture): git from
//! facts.json, the files of tickets/ and sessions/ under /fixture. A test changes either with `with` or `edit`.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::config::Config;
use crate::facts::{
    strings, text, Check, Entry, Facts, GhPr, JiraEvent, JiraIssue, PrSay, Proc, Review, Run,
};
use crate::module::module_json;
use crate::words::Words;
use crate::Error;

pub const ROOT: &str = "/fixture";
pub const TICKETS: &str = "/fixture/tickets";
pub const CWD: &str = "/work/acme-invoices";
pub const STORY: &str = "/fixture/tickets/acme-invoices/ABC-100";
pub const WORK: &str = "/fixture/tickets/acme-invoices/ABC-100/WORK.md";
/// When the fixture's processes started, as `ps` says it.
pub const STARTED: &str = "Fri Oct  9 02:17:24 2026";

/// Settings that ask nothing of the home folder: the fixture's tickets folder and Jira at `jira_site`.
pub fn config(jira_site: &str) -> Config {
    Config {
        tickets_dir: TICKETS.into(),
        jira_site: jira_site.into(),
    }
}

/// The plugin's own board on the fixture, `tests/fixture/board.js`, as JSON: what the reader must give.
pub fn fixture_board() -> Value {
    module_json(include_str!("../../../ticketboard/tests/fixture/board.js"))
}

/// What the plugin's hooks ask of the program, `tests/fixture/asks.js`: an example ask for each word.
pub fn fixture_asks() -> Value {
    module_json(include_str!("../../../ticketboard/tests/fixture/asks.js"))
}

/// `scenarios.json` of the plugin's fixture folder: the made-up worlds, one JSON list.
pub fn fixture_json(name: &str) -> Value {
    let text = fs::read_to_string(fixture().join(name)).expect("the fixture's file is there");
    serde_json::from_str(&text).expect("JSON")
}

/// A recording of the plugin's fixture folder, `board.js` or `boards.js`: what this program answered, written by its
/// tests with `UPDATE_FIXTURE=1`. Read when asked, not built in, so a new recording needs no rebuild. None: not there.
pub fn fixture_module(name: &str) -> Option<Value> {
    fs::read_to_string(fixture().join(name))
        .ok()
        .map(|text| module_json(&text))
}

#[derive(Clone)]
pub struct Fake {
    facts: Value,
    files: BTreeMap<String, String>,
    /// Every folder answers "not a git repository".
    pub outside_git: bool,
    /// Each ask for a repo's push runs, as "<host_repo> <branch>" (shared by the copies; `Facts` is `Sync`).
    pub push_asked: Arc<Mutex<Vec<String>>>,
}

pub(crate) fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ticketboard/tests/fixture")
}

/// Every file under `dir`, named by `as_path` plus its own path below `dir`.
fn walk(dir: &Path, as_path: &str, out: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(dir)
        .expect("the fixture folder is there")
        .flatten()
    {
        let name = format!("{as_path}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            walk(&entry.path(), &name, out);
        } else {
            out.insert(name, fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
}

impl Fake {
    pub fn new() -> Fake {
        let facts = fs::read_to_string(fixture().join("facts.json"))
            .expect("the fixture's facts.json is there");
        let mut files = BTreeMap::new();
        walk(&fixture().join("tickets"), TICKETS, &mut files);
        walk(
            &fixture().join("sessions"),
            &format!("{ROOT}/sessions"),
            &mut files,
        );
        Fake {
            facts: serde_json::from_str(&facts).expect("facts.json is JSON"),
            files,
            outside_git: false,
            push_asked: Arc::default(),
        }
    }

    /// A copy with `facts` merged over the top-level facts, and `files` (path to text, or null to remove) applied.
    pub fn with(&self, facts: Value, files: Value) -> Fake {
        let mut copy = self.clone();
        for (key, value) in facts.as_object().into_iter().flatten() {
            copy.facts[key] = value.clone();
        }
        for (path, text) in files.as_object().into_iter().flatten() {
            if let Some(text) = text.as_str() {
                copy.files.insert(path.clone(), text.to_string());
            } else {
                copy.files.remove(path);
            }
        }
        copy
    }

    /// A copy with one file's text changed by `change`.
    pub fn edit(&self, path: &str, change: impl Fn(&str) -> String) -> Fake {
        let text = change(self.files.get(path).map_or("", String::as_str));
        self.with(Value::Null, serde_json::json!({ path: text }))
    }

    /// One top-level fact as the fixture has it, for a test to change and put back with `with`.
    pub fn fact(&self, key: &str) -> Value {
        self.facts[key].clone()
    }

    /// A new ticket: on main, no branches, no PRs.
    pub fn new_ticket() -> Fake {
        Fake::new().with(
            serde_json::json!({"head": "main", "local": ["main"], "refs": {"acme-invoices": ["main"]},
                "prs": {}, "runs": {}}),
            Value::Null,
        )
    }

    /// The fixture with WORK.md's every `old` replaced by its `new`, each `old` there first.
    pub fn edited(pairs: &[(&str, &str)]) -> Fake {
        Fake::new().edit(WORK, |text| {
            pairs.iter().fold(text.to_string(), |text, (old, new)| {
                assert!(text.contains(old), "WORK.md has no {old:?}");
                text.replace(old, new)
            })
        })
    }

    /// The PRs asked for in `repo`: its own, else the shared ones.
    fn prs_in(&self, repo: &Path) -> Value {
        let own = &self.facts["repo_prs"][Words::basename(repo)];
        match own.is_null() {
            true => self.facts["prs"].clone(),
            false => own.clone(),
        }
    }

    fn runs_of(&self, list: &Value) -> Vec<Run> {
        list.as_array()
            .into_iter()
            .flatten()
            .map(Run::from_json)
            .collect()
    }

    /// The fixture's Jira; the card's why when it has none (`jira: null`).
    fn jira(&self) -> Result<&Value, Error> {
        let jira = &self.facts["jira"];
        match jira.is_null() {
            true => Err(Error::JiraLogin("No Jira credentials.".into())),
            false => Ok(jira),
        }
    }

    fn names(&self, key: &str) -> Vec<String> {
        self.facts[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect()
    }
}

/// A review as the fixture's facts write it: the plugin's JSON names, a field left out is the default's.
fn review_of(v: &Value) -> Review {
    let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
    let count = |key: &str| {
        v[key]
            .as_u64()
            .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX))
    };
    let checks = list("checks")
        .iter()
        .map(|c| Check {
            name: text(c, "name"),
            bucket: text(c, "bucket"),
            required: c["required"].as_bool() == Some(true),
            url: text(c, "url"),
            note: text(c, "note"),
        })
        .collect();
    let said = list("said")
        .iter()
        .map(|c| PrSay {
            key: text(c, "key"),
            id: text(c, "id"),
            kind: text(c, "kind"),
            by: text(c, "by"),
            place: text(c, "where"),
            text: text(c, "text"),
            url: text(c, "url"),
        })
        .collect();
    Review {
        head: text(v, "head"),
        checks,
        decision: text(v, "decision"),
        approvals: count("approvals"),
        changes: count("changes"),
        threads: count("threads"),
        comments: count("comments"),
        said,
    }
}

impl Facts for Fake {
    fn root(&self, cwd: &Path) -> Option<PathBuf> {
        (!self.outside_git).then(|| cwd.to_path_buf())
    }

    fn git_info(&self, cwd: &Path) -> (String, String) {
        let found = &self.facts["git"][cwd.to_string_lossy().as_ref()];
        let part = |at: usize| found[at].as_str().unwrap_or_default().to_string();
        (part(0), part(1))
    }

    fn sessions_dir(&self) -> PathBuf {
        let dir = self.facts["sessions_dir"].as_str().unwrap_or("nowhere");
        Path::new(ROOT).join(dir) // a full path stays as it is
    }

    fn own_pid(&self) -> i64 {
        self.facts["own_pid"].as_i64().unwrap_or(-1)
    }

    fn processes(&self, pids: &[i64]) -> BTreeMap<i64, Proc> {
        let listed = |key: &str| -> Vec<i64> {
            self.facts[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .collect()
        };
        let (alive, exiting) = (listed("alive"), listed("exiting"));
        pids.iter()
            .filter(|pid| alive.contains(pid) || exiting.contains(pid))
            .map(|pid| {
                let start = self.facts["starts"][pid.to_string()].as_str();
                let stuck = exiting.contains(pid);
                let proc = Proc {
                    start: start.unwrap_or(STARTED).to_string(),
                    stat: (if stuck { "?Es" } else { "S+" }).to_string(),
                };
                (*pid, proc)
            })
            .collect()
    }

    fn head(&self, repo: &Path) -> String {
        match self.facts["repo"].as_str() == Some(&Words::basename(repo)) {
            true => self.facts["head"].as_str().unwrap_or("").to_string(),
            false => String::new(),
        }
    }

    fn local(&self, _repo: &Path) -> Vec<String> {
        self.names("local")
    }

    fn branches(&self, repo: &Path) -> Vec<String> {
        self.facts["refs"][Words::basename(repo)]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect()
    }

    fn default_branch(&self, repo: &Path) -> String {
        self.facts["default_branch"][Words::basename(repo)]
            .as_str()
            .unwrap_or("main")
            .to_string()
    }

    fn test_present(&self, _repo: &Path, _at: &str, class: &str, method: &str) -> Option<bool> {
        let wanted = format!("{class}#{method}");
        Some(self.names("tests").contains(&wanted))
    }

    fn prs_for(&self, repo: &Path, branch: &str) -> Vec<GhPr> {
        let follow_up = format!("{branch}-");
        self.prs_in(repo)
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(head, _)| *head == branch || head.starts_with(&follow_up))
            .map(|(head, pr)| GhPr {
                head: head.clone(),
                ..GhPr::from_json(pr)
            })
            .collect()
    }

    fn pr_info(&self, _repo: &Path, pr: &GhPr) -> Review {
        let number = pr.number.to_string();
        let checks = &self.facts["checks"][&number];
        let mut said = serde_json::json!({"checks": if checks.is_null() { serde_json::json!([]) } else { checks.clone() }});
        for (key, value) in self.facts["reviews"][&number]
            .as_object()
            .into_iter()
            .flatten()
        {
            said[key] = value.clone();
        }
        review_of(&said)
    }

    fn runs(&self, _repo: &Path, branch: &str) -> Vec<Run> {
        self.runs_of(&self.facts["runs"][branch])
    }

    fn push_runs(&self, host_repo: &str, branch: &str) -> Option<Vec<Run>> {
        if let Ok(mut asked) = self.push_asked.lock() {
            asked.push(format!("{host_repo} {branch}"));
        }
        let none = self.facts.get("key_prs") == Some(&Value::Null);
        (!none).then(|| self.runs_of(&self.facts["push_runs"][host_repo]))
    }

    fn key_prs(&self, _repo: &Path, key: &str) -> Option<Vec<GhPr>> {
        if self.facts.get("key_prs") == Some(&Value::Null) {
            return None;
        }
        let nodes = self.facts["key_prs"][key].clone();
        GhPr::naming(&json!({"data": {"search": {"nodes": nodes}}}), key)
    }

    fn jira_site(&self) -> Result<String, Error> {
        Ok("https://jira.example".into())
    }

    fn jira_issues(&self, keys: &[String]) -> Result<Vec<JiraIssue>, Error> {
        let issues = self.jira()?["issues"].as_object();
        Ok(issues
            .into_iter()
            .flatten()
            .filter(|(key, _)| keys.contains(key))
            .map(|(_, issue)| JiraIssue::from_json(issue))
            .collect())
    }

    fn jira_events(&self, key: &str) -> Result<Vec<JiraEvent>, Error> {
        let events = self.facts["jira"]["events"][key].as_array();
        Ok(events
            .into_iter()
            .flatten()
            .map(JiraEvent::from_json)
            .collect())
    }

    fn jira_probe(&self, keys: &[String], parent: &str) -> Result<BTreeMap<String, String>, Error> {
        let jira = self.jira()?;
        let mut wanted = keys.to_vec();
        wanted.extend(strings(&jira["children"][parent]));
        Ok(jira["issues"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| wanted.contains(key))
            .map(|(key, issue)| (key.clone(), text(issue, "updated")))
            .collect())
    }

    fn jira_sync(&self, _story: &str, _cwd: &Path) -> bool {
        self.facts["sync_fails"].as_bool() != Some(true)
    }

    fn siblings(&self, root: &Path) -> Vec<PathBuf> {
        let parent = root.parent().unwrap_or(Path::new("/"));
        self.names("siblings")
            .iter()
            .map(|name| parent.join(name))
            .collect()
    }

    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String> {
        let refs = self.facts["refs"][Words::basename(repo)].as_array();
        let mut found: Vec<String> = refs
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|n| !Words::key_of(n, keys).is_empty())
            .map(String::from)
            .collect();
        found.sort();
        found
    }

    fn read(&self, path: &Path) -> Option<String> {
        self.files.get(path.to_string_lossy().as_ref()).cloned()
    }

    fn list(&self, dir: &Path) -> Option<Vec<Entry>> {
        let prefix = format!("{}/", dir.to_string_lossy().trim_end_matches('/'));
        let mut found: BTreeMap<&str, bool> = BTreeMap::new();
        for path in self.files.keys().filter(|p| p.starts_with(&prefix)) {
            let rest = &path[prefix.len()..];
            found.insert(rest.split('/').next().unwrap_or(""), rest.contains('/'));
        }
        (!found.is_empty()).then(|| {
            found
                .into_iter()
                .map(|(name, dir)| Entry {
                    name: name.to_string(),
                    dir,
                })
                .collect()
        })
    }

    fn files(&self, root: &Path) -> Vec<PathBuf> {
        let prefix = format!("{}/", root.to_string_lossy().trim_end_matches('/'));
        let plain = |path: &&String| {
            !path[prefix.len()..]
                .split('/')
                .any(|part| part.starts_with('.'))
        };
        self.files
            .keys()
            .filter(|p| p.starts_with(&prefix))
            .filter(plain)
            .map(PathBuf::from)
            .collect()
    }

    fn exists(&self, path: &Path) -> bool {
        let name = path.to_string_lossy();
        self.files.contains_key(name.as_ref())
            || self.list(path).is_some()
            || !self.facts["refs"][Words::basename(path)].is_null()
            || !self.facts["git"][name.as_ref()].is_null()
    }

    fn mtime(&self, _path: &Path) -> Option<i64> {
        Some(self.now_ms())
    }

    fn now_ms(&self) -> i64 {
        self.facts["now_ms"].as_i64().unwrap_or(0)
    }
}

impl Default for Fake {
    fn default() -> Self {
        Fake::new()
    }
}
