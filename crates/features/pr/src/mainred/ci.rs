use prw_core::githost::CheckRun;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_store::check::FailedRepo;
use prw_types::clock;
use prw_types::settings::Repo;
use serde_json::{json, Value};

const NOT_MAINS: [&str; 2] = ["stale main", "dependabot"];

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

fn name(run: &CheckRun) -> &str {
    run.name.as_deref().unwrap_or_default()
}

fn state_of(run: &CheckRun) -> &'static str {
    if !run.status.eq_ignore_ascii_case("completed") {
        "running"
    } else if PASSED
        .iter()
        .any(|ok| run.conclusion.eq_ignore_ascii_case(ok))
    {
        "green"
    } else {
        "red"
    }
}

fn red_since(state: &str, failing: &[Value], before: Option<&Value>) -> Value {
    let kept = before.map_or(Value::Null, |ci| ci["redSince"].clone());
    match state {
        "red" if kept.is_null() => failing[0]["at"].clone(),
        "green" => Value::Null,
        _ => kept,
    }
}

fn said(why: &str) -> String {
    let text = why.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(200).collect()
}

pub(super) struct Ci<'a> {
    before: Option<&'a Value>,
    now: &'a str,
}

impl<'a> Ci<'a> {
    pub fn at(before: Option<&'a Value>, now: &'a str) -> Ci<'a> {
        Ci { before, now }
    }

    pub fn of(&self, runs: &[CheckRun]) -> Value {
        let (before, now) = (self.before, self.now);
        let runs: Vec<&CheckRun> = runs
            .iter()
            .filter(|run| !NOT_MAINS.contains(&name(run).trim().to_lowercase().as_str()))
            .collect();
        let mut failing: Vec<Value> = runs
            .iter()
            .filter(|run| state_of(run) == "red")
            .map(|run| {
                let at = Some(run.completed.as_str())
                    .filter(|at| !at.is_empty())
                    .unwrap_or(now);
                json!({"name": run.name, "url": run.url, "at": at})
            })
            .collect();
        failing.sort_by(|a, b| text(a, "at").cmp(text(b, "at")));
        let mut going: Vec<Value> = runs
            .iter()
            .filter(|run| state_of(run) == "running")
            .map(|run| {
                json!({
                    "name": name(run),
                    "status": run.status.to_lowercase(),
                    "url": run.url.as_deref().unwrap_or_default(),
                    "started": run.started,
                })
            })
            .collect();
        going.sort_by(|a, b| {
            let (a, b) = (text(a, "started"), text(b, "started"));
            (a.is_empty(), a).cmp(&(b.is_empty(), b))
        });
        let running = going.len();
        let state = match (runs.is_empty(), failing.is_empty(), running) {
            (true, ..) => "none",
            (_, false, _) => "red",
            (_, _, 1..) => "running",
            _ => "green",
        };
        let commit = runs.first().map_or("", |run| run.sha.as_str());
        json!({"state": state, "sha": (!commit.is_empty()).then(|| &commit[..commit.len().min(7)]),
            "commit": (!commit.is_empty()).then_some(commit), "failing": failing, "running": running,
            "going": going, "redSince": red_since(state, &failing, before), "readAt": now, "error": null})
    }

    pub fn failed(&self, why: &str) -> Value {
        let (before, now) = (self.before, self.now);
        let mut kept = before
            .filter(|ci| ci["state"].is_string())
            .cloned()
            .unwrap_or_else(|| {
                json!({"state": "unknown", "sha": null, "commit": null, "failing": [], "running": 0,
                    "going": [], "redSince": null, "readAt": null})
            });
        let since = if kept["error"].is_null() {
            json!(now)
        } else {
            kept["failedAt"].clone()
        };
        kept["error"] = json!(why);
        kept["failedAt"] = since;
        kept
    }

    pub fn read(&self, reads: &dyn GitHost, repo: &Repo, commit: &str) -> Value {
        self.settle(&reads.check_runs(repo, commit))
    }

    pub fn settle(&self, got: &Result<Vec<CheckRun>, HostError>) -> Value {
        match got {
            Ok(runs) => self.of(runs),
            Err(HostError::Garbled { .. }) => self.failed("GitHub's answer was no list of checks"),
            Err(why) => self.failed(&said(&why.to_string())),
        }
    }

    pub fn unread(&self, unread: &[FailedRepo], repo: &Repo) -> Value {
        let why = unread
            .iter()
            .find(|one| one.repo == repo.name.as_str())
            .map_or("GitHub was not read", |one| one.why.as_str());
        self.failed(&said(why))
    }

    pub fn unchanged(&self) -> Value {
        let mut kept = self
            .before
            .filter(|ci| ci["state"].is_string())
            .cloned()
            .unwrap_or_else(|| {
                json!({"state": "none", "sha": null, "commit": null, "failing": [], "running": 0,
                    "going": [], "redSince": null, "readAt": null, "error": null})
            });
        kept["readAt"] = json!(self.now);
        kept["error"] = Value::Null;
        kept
    }
}

pub fn secs(stamp: &str) -> i64 {
    clock::parse(stamp).unwrap_or(0)
}

#[cfg(test)]
#[path = "tests/ci.rs"]
mod tests;
