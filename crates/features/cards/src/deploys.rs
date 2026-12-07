use std::time::Duration;

use prw_core::branches::Branches;
use prw_core::environment::Environment;
use prw_core::process::Failed;
use prw_core::prreads::PrReads;
use prw_core::GithubError;
use prw_store::memory::Memory;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::reponame::RepoName;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::Repo;
use serde_json::{json, Map, Value};

const KEY: &str = "deploys";
const LIMIT: Duration = Duration::from_secs(30);
const YES: &str = "yes";
const NO: &str = "no";
const UNKNOWN: &str = "unknown";

pub struct Shown {
    pub key: String,
    pub repo: Repo,
    pub merge: String,
}

pub struct Deploys(Value);

struct FileRead {
    etag: Option<String>,
    revision: String,
    why: String,
}

impl FileRead {
    fn of(kept: &Value) -> FileRead {
        let text = |name: &str| kept[name].as_str().unwrap_or_default().to_string();
        FileRead {
            etag: kept["etag"].as_str().map(String::from),
            revision: text("revision"),
            why: text("why"),
        }
    }

    fn json(&self) -> Value {
        json!({"etag": self.etag, "revision": self.revision, "why": self.why})
    }

    fn failed(why: String) -> FileRead {
        FileRead {
            etag: None,
            revision: String::new(),
            why,
        }
    }
}

fn said(failed: Failed) -> String {
    match failed {
        Failed::TimedOut => "gh did not answer in time".into(),
        Failed::Said(why) => why,
    }
}

impl Deploys {
    pub fn of(conn: &Connection) -> Deploys {
        let kept = Memory::on(conn).get(KEY).ok().flatten();
        let value = kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        Deploys(value)
    }

    pub fn keep(&self, conn: &Connection, now: i64) -> Result<(), Failure> {
        let text = self.0.to_string();
        if Memory::on(conn).get(KEY)?.as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        Memory::on(conn).set(KEY, &text, now)
    }

    pub fn chips(&self, key: &str) -> Value {
        let chips = self.0["prs"][key].as_array().into_iter().flatten();
        Value::Array(
            chips
                .map(|chip| {
                    json!({"name": chip["name"], "state": chip["state"], "why": chip["why"]})
                })
                .collect(),
        )
    }

    pub fn refresh(
        &mut self,
        shown: &[Shown],
        envs: &dyn Fn(&RepoName) -> Vec<Environment>,
        reads: &dyn PrReads,
        branches: &dyn Branches,
    ) {
        let old_files = self.0["files"].as_object().cloned().unwrap_or_default();
        let old_prs = self.0["prs"].as_object().cloned().unwrap_or_default();
        let mut files = Map::new();
        let mut prs = Map::new();
        for one in shown {
            let list = envs(&one.repo.name);
            if list.is_empty() {
                continue;
            }
            let before = old_prs.get(&one.key);
            let chips: Vec<Value> = list
                .iter()
                .map(|env| {
                    let file = Self::file(&mut files, &old_files, branches, &one.repo.host, env);
                    Self::chip(one, env, &file, before, reads)
                })
                .collect();
            prs.insert(one.key.clone(), Value::Array(chips));
        }
        self.0 = json!({"files": files, "prs": prs});
    }

    fn file(
        files: &mut Map<String, Value>,
        old: &Map<String, Value>,
        branches: &dyn Branches,
        host: &str,
        env: &Environment,
    ) -> FileRead {
        let at = format!("{host} {} {} {}", env.repo, env.file, env.pattern);
        if let Some(done) = files.get(&at) {
            return FileRead::of(done);
        }
        let kept = old.get(&at).map(FileRead::of);
        let etag = kept
            .as_ref()
            .filter(|kept| !kept.revision.is_empty())
            .and_then(|kept| kept.etag.clone());
        let slug: RepoSlug = match env.repo.parse() {
            Ok(slug) => slug,
            Err(why) => return FileRead::failed(format!("{} not read: {why}", env.file)),
        };
        let read = match branches.file_since(host, &slug, &env.file, etag) {
            Ok((etag, body)) => match env.revision(&body) {
                Some(revision) => FileRead {
                    etag,
                    revision,
                    why: String::new(),
                },
                None => FileRead::failed(format!("no match for the pattern in {}", env.file)),
            },
            Err(GithubError::NotModified(_)) if kept.as_ref().is_some_and(|k| k.why.is_empty()) => {
                kept.unwrap_or_else(|| FileRead::failed(String::new()))
            }
            Err(error) => FileRead::failed(format!("{} not read: {error}", env.file)),
        };
        files.insert(at, read.json());
        read
    }

    fn chip(
        one: &Shown,
        env: &Environment,
        file: &FileRead,
        before: Option<&Value>,
        reads: &dyn PrReads,
    ) -> Value {
        let chip = |state: &str, why: String| json!({"name": env.name, "state": state, "why": why, "revision": file.revision});
        if one.merge.is_empty() {
            return chip(UNKNOWN, "no merge commit".into());
        }
        if !file.why.is_empty() {
            return chip(UNKNOWN, file.why.clone());
        }
        let known = before
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|old| old["name"] == env.name && old["revision"] == file.revision)
            .and_then(|old| old["state"].as_str())
            .filter(|state| [YES, NO].contains(state));
        if let Some(state) = known {
            return chip(state, String::new());
        }
        match reads.compare_heads(&one.repo, &one.merge, &file.revision, LIMIT) {
            Err(error) => chip(
                UNKNOWN,
                format!(
                    "{} not found in {}: {}",
                    file.revision,
                    one.repo.repo,
                    said(error)
                ),
            ),
            Ok(text) => match serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|answer| answer["behind"].as_u64())
            {
                Some(0) => chip(YES, String::new()),
                Some(_) => chip(NO, String::new()),
                None => chip(UNKNOWN, "GitHub's compare answer is not readable".into()),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/deploys.rs"]
mod tests;
