use std::collections::HashMap;

use prw_reviews::Runs;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;

pub struct RunPicker;

impl RunPicker {
    pub fn did(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        let Some((repo, number)) = get("repo")
            .parse()
            .ok()
            .filter(|repo: &prw_types::reponame::RepoName| Self::is_name(repo.as_str()))
            .zip(get("pr").parse::<u64>().ok().map(prw_types::PrNumber::new))
        else {
            return Self::failed(400, "no such repo or PR");
        };
        let key = PrKey::new(repo, number).to_string();
        let at = get("at");
        if !at.is_empty() && (at.len() != 20 || clock::parse(at).is_none()) {
            return Self::failed(400, "no such time");
        }
        let now = clock::now();
        let read = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                if at.is_empty() {
                    Runs::list(&conn, &key)
                        .map(|listed| Some(Self::picker(&listed, now)))
                        .map_err(Read::from)
                } else {
                    Runs::one(&conn, &key, at)
                        .map(|run| run.map(|run| Self::panel(&key, &run, now)))
                        .map_err(Read::from)
                }
            });
        match read {
            Ok(Some(found)) => (200, found),
            Ok(None) => Self::failed(404, "no such run"),
            Err(why) => Self::failed(500, &why.to_string()),
        }
    }

    fn picker(listed: &[Value], now: i64) -> Value {
        let text = |run: &Value, name: &str| run[name].as_str().unwrap_or("").to_string();
        let runs: Vec<Value> = listed
            .iter()
            .map(|run| {
                let when =
                    clock::parse(&text(run, "at")).map_or(String::new(), |at| clock::when(at, now));
                let label = [when, text(run, "head"), text(run, "outcome")]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ");
                let findings = run["findings"].as_i64().unwrap_or(0);
                json!({"at": run["at"], "label": label, "tone": if findings > 0 { "amber" } else { "" }, "findings": findings})
            })
            .collect();
        let pick = runs
            .iter()
            .find(|run| run["findings"].as_i64().unwrap_or(0) > 0)
            .or(runs.first())
            .map(|run| run["at"].clone());
        json!({"runs": runs, "pick": pick})
    }

    fn panel(key: &str, run: &Value, now: i64) -> Value {
        let done = json!({
            "steps": run["steps"], "did": run["did"], "title": run["title"],
            "startedAt": run["startedAt"], "endedAt": run["endedAt"], "head": run["head"],
        });
        let given = json!({
            "key": key, "running": false, "done": done,
            "result": {"tone": run["tone"], "words": run["outcome"]},
        });
        json!({"panel": prw_cards::Did::panel(&given, now)})
    }

    fn failed(code: u16, message: &str) -> (u16, Value) {
        (code, json!({"ok": false, "message": message}))
    }

    fn is_name(text: &str) -> bool {
        !text.starts_with('.')
            && !text.is_empty()
            && text
                .chars()
                .all(|one| one.is_alphanumeric() || "_.-".contains(one))
    }

    pub fn answer(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        let Some((repo, number)) = get("repo")
            .parse()
            .ok()
            .filter(|repo: &prw_types::reponame::RepoName| Self::is_name(repo.as_str()))
            .zip(get("pr").parse::<u64>().ok().map(prw_types::PrNumber::new))
        else {
            return Self::failed(400, "no such repo or PR");
        };
        let key = PrKey::new(repo, number).to_string();
        let at = get("at");
        if !at.is_empty() && (at.len() != 20 || clock::parse(at).is_none()) {
            return Self::failed(400, "no such time");
        }
        let read = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                if at.is_empty() {
                    Runs::list(&conn, &key).map(|listed| Some(json!({"runs": listed})))
                } else {
                    Runs::one(&conn, &key, at).map(|run| run.map(|run| json!({"run": run})))
                }
                .map_err(Read::from)
            });
        match read {
            Ok(Some(found)) => (200, found),
            Ok(None) => Self::failed(404, "no such run"),
            Err(why) => Self::failed(500, &why.to_string()),
        }
    }
}
