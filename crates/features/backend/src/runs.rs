use std::collections::HashMap;

use prw_answers::did::{DidPanelWire, DidPicker, DidRun};
use prw_answers::refusal::Refusal;
use prw_reviews::Runs;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::reponame::RepoName;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;

pub struct RunPicker;

impl RunPicker {
    fn pr_from_query(ask: &HashMap<String, String>) -> Result<PrKey, Refusal> {
        let repo_raw = ask.get("repo").map_or("", String::as_str);
        let num_raw = ask.get("pr").map_or("", String::as_str);
        let Some((repo, number)) = repo_raw
            .parse()
            .ok()
            .filter(|repo: &RepoName| Self::is_name(repo.as_str()))
            .zip(num_raw.parse::<u64>().ok().map(prw_types::PrNumber::new))
        else {
            return Err(Refusal::bad_input("no such repo or PR"));
        };
        Ok(PrKey::new(repo, number))
    }

    fn check_at(at: &str) -> Result<(), Refusal> {
        if !at.is_empty() && (at.len() != 20 || clock::parse(at).is_none()) {
            return Err(Refusal::bad_input("no such time"));
        }
        Ok(())
    }

    pub fn did_picker_typed(state_dir: &StateDir, pr: &PrKey) -> Result<DidPicker, Refusal> {
        if pr.repo().is_empty() || !Self::is_name(pr.repo()) {
            return Err(Refusal::bad_input("no such repo or PR"));
        }
        Self::picker_by_key(state_dir, &pr.to_string())
    }

    pub fn did_panel_typed(
        state_dir: &StateDir,
        pr: &PrKey,
        at: &str,
    ) -> Result<DidPanelWire, Refusal> {
        if pr.repo().is_empty() || !Self::is_name(pr.repo()) {
            return Err(Refusal::bad_input("no such repo or PR"));
        }
        if at.is_empty() {
            return Err(Refusal::bad_input("no such time"));
        }
        Self::check_at(at)?;
        Self::panel_by_key(state_dir, &pr.to_string(), at)
    }

    pub fn did_query(
        state_dir: &StateDir,
        ask: &HashMap<String, String>,
    ) -> Result<Value, Refusal> {
        let pr = Self::pr_from_query(ask)?;
        let at = ask.get("at").map_or("", String::as_str);
        Self::check_at(at)?;
        let key = pr.to_string();
        if at.is_empty() {
            let picker = Self::picker_by_key(state_dir, &key)?;
            serde_json::to_value(picker).map_err(|why| Refusal::failed(why.to_string()))
        } else {
            let panel = Self::panel_by_key(state_dir, &key, at)?;
            serde_json::to_value(panel).map_err(|why| Refusal::failed(why.to_string()))
        }
    }

    fn picker_by_key(state_dir: &StateDir, key: &str) -> Result<DidPicker, Refusal> {
        let now = clock::now();
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let listed = Runs::list(&conn, key).map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(Self::picker(&listed, now))
    }

    fn panel_by_key(state_dir: &StateDir, key: &str, at: &str) -> Result<DidPanelWire, Refusal> {
        let now = clock::now();
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let found = Runs::one(&conn, key, at).map_err(|why| Refusal::failed(why.to_string()))?;
        let Some(run) = found else {
            return Err(Refusal::not_found("no such run"));
        };
        Ok(Self::panel(key, &run, now))
    }

    fn picker(listed: &[Value], now: i64) -> DidPicker {
        let text = |run: &Value, name: &str| run[name].as_str().unwrap_or("").to_string();
        let runs: Vec<DidRun> = listed
            .iter()
            .map(|run| {
                let when =
                    clock::parse(&text(run, "at")).map_or(String::new(), |at| clock::when(at, now));
                let label = [when, text(run, "head"), text(run, "outcome")]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ");
                let findings = run["findings"]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0);
                DidRun {
                    at: text(run, "at"),
                    label,
                    tone: if findings > 0 { "amber" } else { "" }.into(),
                    findings,
                }
            })
            .collect();
        let pick = runs
            .iter()
            .find(|run| run.findings > 0)
            .or(runs.first())
            .map(|run| run.at.clone());
        DidPicker { runs, pick }
    }

    fn panel(key: &str, run: &Value, now: i64) -> DidPanelWire {
        let done = json!({
            "steps": run["steps"], "did": run["did"], "title": run["title"],
            "startedAt": run["startedAt"], "endedAt": run["endedAt"], "head": run["head"],
        });
        let given = json!({
            "key": key, "running": false, "done": done,
            "result": {"tone": run["tone"], "words": run["outcome"]},
        });
        DidPanelWire {
            panel: prw_cards::Did::panel_typed(&given, now),
        }
    }

    fn is_name(text: &str) -> bool {
        !text.starts_with('.')
            && !text.is_empty()
            && text
                .chars()
                .all(|one| one.is_alphanumeric() || "_.-".contains(one))
    }

    pub fn runs_query(
        state_dir: &StateDir,
        ask: &HashMap<String, String>,
    ) -> Result<Value, Refusal> {
        let pr = Self::pr_from_query(ask)?;
        let at = ask.get("at").map_or("", String::as_str);
        Self::check_at(at)?;
        let key = pr.to_string();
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
            Ok(Some(found)) => Ok(found),
            Ok(None) => Err(Refusal::not_found("no such run")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }
}
