//! The reader's facts from the plugin's own fixture (plugins/ticketboard/ticketboard/tests/fixture): git from
//! facts.json, the files of tickets/ and sessions/ under /fixture. A test changes either with `with` or `edit`.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::facts::{Entry, Facts};
use crate::words::{basename, key_of};

pub const ROOT: &str = "/fixture";
pub const TICKETS: &str = "/fixture/tickets";
pub const CWD: &str = "/work/acme-invoices";

#[derive(Clone)]
pub struct Fake {
    facts: Value,
    files: BTreeMap<String, String>,
    /// Every folder answers "not a git repository".
    pub outside_git: bool,
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/ticketboard/ticketboard/tests/fixture")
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

impl Facts for Fake {
    fn root(&self, cwd: &Path) -> Option<PathBuf> {
        (!self.outside_git).then(|| cwd.to_path_buf())
    }

    fn head(&self, repo: &Path) -> String {
        match self.facts["repo"].as_str() == Some(&basename(repo)) {
            true => self.facts["head"].as_str().unwrap_or("").to_string(),
            false => String::new(),
        }
    }

    fn local(&self, _repo: &Path) -> Vec<String> {
        self.names("local")
    }

    fn siblings(&self, root: &Path) -> Vec<PathBuf> {
        let parent = root.parent().unwrap_or(Path::new("/"));
        self.names("siblings")
            .iter()
            .map(|name| parent.join(name))
            .collect()
    }

    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String> {
        let refs = self.facts["refs"][basename(repo)].as_array();
        let mut found: Vec<String> = refs
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|n| !key_of(n, keys).is_empty())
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
            || !self.facts["refs"][basename(path)].is_null()
            || !self.facts["git"][name.as_ref()].is_null()
    }
}

impl Default for Fake {
    fn default() -> Self {
        Fake::new()
    }
}
