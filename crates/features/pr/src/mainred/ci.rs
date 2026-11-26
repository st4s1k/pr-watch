use prw_core::clock;
use prw_core::github::Github;
use prw_core::settings::Repo;
use serde_json::{json, Value};

pub const RUNS: &str = "[.check_runs[] | {name: .name, status: .status, conclusion: .conclusion, url: .details_url, sha: .head_sha, started: .started_at, completed: .completed_at}]";

const NOT_MAINS: [&str; 2] = ["stale main", "dependabot"];

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

fn state_of(run: &Value) -> &'static str {
    if !text(run, "status").eq_ignore_ascii_case("completed") {
        "running"
    } else if PASSED
        .iter()
        .any(|ok| text(run, "conclusion").eq_ignore_ascii_case(ok))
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
        "red" => kept,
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

    pub fn of(&self, runs: &[Value]) -> Value {
        let (before, now) = (self.before, self.now);
        let runs: Vec<&Value> = runs
            .iter()
            .filter(|run| !NOT_MAINS.contains(&text(run, "name").trim().to_lowercase().as_str()))
            .collect();
        let mut failing: Vec<Value> = runs
            .iter()
            .filter(|run| state_of(run) == "red")
            .map(|run| {
                let at = Some(text(run, "completed"))
                    .filter(|at| !at.is_empty())
                    .unwrap_or(now);
                json!({"name": run["name"], "url": run["url"], "at": at})
            })
            .collect();
        failing.sort_by(|a, b| text(a, "at").cmp(text(b, "at")));
        let mut going: Vec<Value> = runs
            .iter()
            .filter(|run| state_of(run) == "running")
            .map(|run| {
                json!({
                    "name": text(run, "name"),
                    "status": text(run, "status").to_lowercase(),
                    "url": text(run, "url"),
                    "started": text(run, "started"),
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
        let commit = runs.first().map_or("", |run| text(run, "sha"));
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

    pub fn read(&self, github: &Github, repo: &Repo, commit: &str) -> Value {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            repo.repo
        );
        let runs = github
            .read(repo, &["api", &path, "--jq", RUNS])
            .map_err(|why| said(&why.to_string()))
            .and_then(|out| {
                serde_json::from_str::<Vec<Value>>(&out)
                    .map_err(|_| "GitHub's answer was no list of checks".to_string())
            });
        match runs {
            Ok(runs) => self.of(&runs),
            Err(why) => self.failed(&why),
        }
    }
}

pub fn secs(stamp: &str) -> i64 {
    clock::parse(stamp).unwrap_or(0)
}

#[cfg(test)]
#[path = "tests/ci.rs"]
mod tests;
