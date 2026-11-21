//! Main's CI from its check runs: red, running, green, or none, the failing checks and `going` jobs (the earliest first),
//! and when main went red. The runs are as `RUNS` picks them from GitHub's answer, read from the check runs of one commit
//! of main (its newest, or a merge commit): GitHub's latest of each name.
use prw_core::clock;
use prw_core::github::Github;
use prw_core::settings::Repo;
use serde_json::{json, Value};

/// The `--jq` that picks what is read of each check run.
pub const RUNS: &str = "[.check_runs[] | {name: .name, status: .status, conclusion: .conclusion, url: .details_url, sha: .head_sha, started: .started_at, completed: .completed_at}]";

/// Checks that are not main's build: the repos' own Stale main check, and Dependabot's upkeep jobs.
const NOT_MAINS: [&str; 2] = ["stale main", "dependabot"];

/// A finished check run's conclusions that are no failure.
const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

/// A check run's state in one word: red, running or green.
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

/// When main went red: its first red, kept across checks (a new commit, a run again) until main settles green.
fn red_since(state: &str, failing: &[Value], before: Option<&Value>) -> Value {
    let kept = before.map_or(Value::Null, |ci| ci["redSince"].clone());
    match state {
        "red" if kept.is_null() => failing[0]["at"].clone(),
        "red" => kept,
        "green" => Value::Null,
        _ => kept,
    }
}

/// A failure on one line, as long as the Errors panel keeps.
fn said(why: &str) -> String {
    let text = why.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(200).collect()
}

/// Main's CI as one check judges it: `before` is the last check's (None: not read yet), `now` a stamp.
pub(super) struct Ci<'a> {
    before: Option<&'a Value>,
    now: &'a str,
}

impl<'a> Ci<'a> {
    pub fn at(before: Option<&'a Value>, now: &'a str) -> Ci<'a> {
        Ci { before, now }
    }

    /// Main's CI from the check runs.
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

    /// Main's CI as the last check read it, with what this read met (`error`) and when its reads began to fail.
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

    /// Main's CI of `repo` on `commit` now, or the last state with what the read met.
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

/// When `stamp` is, in seconds (0 for a text that is no stamp).
pub fn secs(stamp: &str) -> i64 {
    clock::parse(stamp).unwrap_or(0)
}

#[cfg(test)]
#[path = "tests/ci.rs"]
mod tests;
