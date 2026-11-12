//! The read step's words: what GitHub gave for each repo, with its time and the gh calls in it, and which are slow.
use prw_core::clock;
use prw_pr::check::{Call, RepoRead};
use serde_json::{json, Value};

use crate::steps::{line, took};

/// A repo is slow when it took this many times the others' median and this many seconds more.
const SLOW_TIMES: f64 = 2.0;
const SLOW_SECONDS: f64 = 3.0;

fn secs(from: i64, to: i64) -> f64 {
    (to - from).max(0) as f64 / 1000.0
}

fn median(mut found: Vec<f64>) -> f64 {
    found.sort_by(f64::total_cmp);
    let middle = found.len() / 2;
    if found.len() % 2 == 1 {
        found[middle]
    } else {
        (found[middle - 1] + found[middle]) / 2.0
    }
}

/// Which repos are slow: far over the others' median.
fn slow(repos: &[RepoRead]) -> Vec<bool> {
    repos
        .iter()
        .enumerate()
        .map(|(at, repo)| {
            let others: Vec<f64> = repos
                .iter()
                .enumerate()
                .filter(|(other, one)| *other != at && one.start > 0)
                .map(|(_, one)| secs(one.start, one.end))
                .collect();
            if others.is_empty() || repo.start == 0 {
                return false;
            }
            let (own, middle) = (secs(repo.start, repo.end), median(others));
            own >= SLOW_TIMES * middle && own >= middle + SLOW_SECONDS
        })
        .collect()
}

fn call(call: &Call, slow: bool) -> Value {
    json!({"name": call.name, "start": clock::stamp_ms(call.start), "end": clock::stamp_ms(call.end),
        "tries": call.tries, "slow": slow})
}

/// ("4 repos, 23 PRs", a line per repo (amber for one that failed), `{atOnce, repos}` for the step).
pub fn of(repos: &[RepoRead]) -> (String, Vec<Value>, Value) {
    let slow = slow(repos);
    let (mut lines, mut count, mut shown) = (Vec::new(), 0, Vec::new());
    for (repo, slow) in repos.iter().zip(slow) {
        let longest = repo
            .calls
            .iter()
            .enumerate()
            .max_by_key(|(_, call)| call.end - call.start)
            .map(|(at, _)| at);
        let calls: Vec<Value> = repo
            .calls
            .iter()
            .enumerate()
            .map(|(at, one)| call(one, one.tries > 1 || (slow && Some(at) == longest)))
            .collect();
        let ran = repo.start > 0;
        shown.push(json!({"name": repo.name, "start": ran.then(|| clock::stamp_ms(repo.start)),
            "end": ran.then(|| clock::stamp_ms(repo.end)), "error": repo.error, "slow": slow, "calls": calls}));
        if let Some(why) = &repo.error {
            lines.push(line(&format!("{}: failed: {why}", repo.name), true));
        } else {
            count += repo.prs;
            let plural = if repo.prs == 1 { "" } else { "s" };
            lines.push(line(
                &format!(
                    "{}: {} PR{plural} · {:.1} s",
                    repo.name,
                    repo.prs,
                    took(repo.start, repo.end)
                ),
                false,
            ));
        }
    }
    let plural = if repos.len() == 1 { "" } else { "s" };
    (
        format!("{} repo{plural}, {count} PRs", repos.len()),
        lines,
        json!({"atOnce": repos.len(), "repos": shown}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, start: i64, end: i64, calls: &[(i64, i64, u32)]) -> RepoRead {
        RepoRead {
            name: name.into(),
            start,
            end,
            error: None,
            prs: 1,
            calls: calls
                .iter()
                .enumerate()
                .map(|(at, (start, end, tries))| Call {
                    name: format!("call {at}"),
                    start: *start,
                    end: *end,
                    tries: *tries,
                })
                .collect(),
        }
    }

    #[test]
    fn a_repo_far_over_the_others_is_slow_and_so_is_its_longest_call() {
        let repos = [
            repo("a", 1000, 2000, &[(1000, 2000, 1)]),
            repo("b", 1000, 2100, &[(1000, 2100, 1)]),
            repo("c", 1000, 9000, &[(1000, 2000, 1), (2000, 9000, 1)]),
        ];
        let (_, _, step) = of(&repos);
        let slow: Vec<bool> = step["repos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["slow"] == true)
            .collect();
        assert_eq!(slow, [false, false, true]);
        assert_eq!(step["repos"][2]["calls"][0]["slow"], false);
        assert_eq!(step["repos"][2]["calls"][1]["slow"], true);
        assert_eq!(step["atOnce"], 3);
    }

    #[test]
    fn a_call_tried_again_is_slow_and_a_repo_that_failed_is_an_amber_line() {
        let mut failed = repo("web", 1000, 2000, &[(1000, 2000, 2)]);
        failed.error = Some("took too long".into());
        let (summary, lines, step) = of(&[repo("api", 1000, 4200, &[(1000, 4200, 1)]), failed]);
        assert_eq!(summary, "2 repos, 1 PRs");
        assert_eq!(lines[0]["text"], "api: 1 PR · 3.2 s");
        assert_eq!(
            lines[1],
            json!({"text": "web: failed: took too long", "amber": true})
        );
        assert_eq!(step["repos"][1]["calls"][0]["slow"], true);
        assert_eq!(step["repos"][1]["error"], "took too long");
    }
}
