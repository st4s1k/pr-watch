//! Where a merged PR's deploy stands (ABC-7833-pricing, 2026-10-13: a blocker's code merges in another team's repo, then
//! its deploy run on main puts it in dev; Jira's status says so late or never). Read only; the linked tickets' PRs
//! come in a later part.
use prw_core::clock;

use crate::facts::Run;

/// A merged PR's deploy is followed for 3 days; after that it says merged, and GitHub is not asked.
pub const DEPLOY_DAYS: i64 = 3;

/// `host/owner/name` of a PR's page (`^https?://([^/]+/[^/]+/[^/]+)/pull/`), "" for any other address.
pub fn host_repo(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    let parts: Vec<&str> = rest.splitn(4, '/').collect();
    match parts.as_slice() {
        [host, owner, name, tail]
            if [host, owner, name].iter().all(|p| !p.is_empty()) && tail.starts_with("pull/") =>
        {
            format!("{host}/{owner}/{name}")
        }
        _ => String::new(),
    }
}

/// Merged in the last `DEPLOY_DAYS`: its deploy is followed. No merge date: not followed.
pub fn followed(state: &str, merged_at: &str, now_ms: i64) -> bool {
    state == "MERGED"
        && clock::parse(merged_at)
            .is_some_and(|secs| now_ms - secs * 1000 < DEPLOY_DAYS * 24 * 3600 * 1000)
}

/// A PR in one word and, for a merged one, where its deploy run is.
#[derive(Clone, Debug, PartialEq)]
pub struct Deploy {
    pub state: String,
    pub run: String,
}

/// A PR in one word: open, closed, merged; a merged one's deploy, from its repo's push runs on its base whose
/// workflow's name says deploy, started after the merge: deployed (one ended green), deploying (one runs), deploy
/// failed (all ended red); merged while there is none. Pure.
pub fn pr_state(state: &str, merged_at: &str, runs: &[Run]) -> Deploy {
    if state != "MERGED" {
        return Deploy {
            state: state.to_lowercase(),
            run: String::new(),
        };
    }
    let after: Vec<&Run> = runs
        .iter()
        .filter(|r| {
            r.workflow.to_lowercase().contains("deploy") && r.created_at.as_str() >= merged_at
        })
        .collect();
    let green = after.iter().rfind(|r| r.conclusion == "success"); // the first after the merge
    let running = after.iter().find(|r| r.status != "completed");
    let last = green.or(running).or(after.first());
    let state = if green.is_some() {
        "deployed"
    } else if running.is_some() {
        "deploying"
    } else if after.is_empty() {
        "merged"
    } else {
        "deploy failed"
    };
    Deploy {
        state: state.into(),
        run: last.map_or(String::new(), |r| r.url.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MERGED: &str = "2026-10-06T09:20:00Z";

    fn run(conclusion: &str, at: &str, status: &str, name: &str) -> Run {
        Run {
            workflow: name.into(),
            status: status.into(),
            conclusion: conclusion.into(),
            created_at: at.into(),
            url: format!(
                "https://github.example/acme/acme-ledger/actions/runs/{}",
                &at[11..16]
            ),
            ..Run::default()
        }
    }

    fn deploy(conclusion: &str) -> Run {
        run(
            conclusion,
            "2026-10-06T09:21:00Z",
            "completed",
            "Pack / Deploy",
        )
    }

    fn word(runs: &[Run]) -> String {
        pr_state("MERGED", MERGED, runs).state
    }

    #[test]
    fn jira_a_merged_prs_deploy_is_a_deploy_run_after_the_merge_green_running_red_none_yet() {
        assert_eq!(
            pr_state("MERGED", MERGED, &[]),
            Deploy {
                state: "merged".into(),
                run: String::new()
            }
        );
        let before = run(
            "failure",
            "2026-10-06T09:00:00Z",
            "completed",
            "Pack / Deploy",
        );
        assert_eq!(word(&[before]), "merged"); // before the merge
        let other = run(
            "success",
            "2026-10-06T09:21:00Z",
            "completed",
            "Code Quality",
        );
        assert_eq!(word(&[other]), "merged"); // no deploy
        let going = run("", "2026-10-06T09:21:00Z", "in_progress", "Pack / Deploy");
        assert_eq!(word(&[going]), "deploying");
        assert_eq!(
            pr_state("MERGED", MERGED, &[deploy("failure")]),
            Deploy {
                state: "deploy failed".into(),
                run: "https://github.example/acme/acme-ledger/actions/runs/09:21".into()
            }
        );
        let later = run(
            "failure",
            "2026-10-06T10:00:00Z",
            "completed",
            "Pack / Deploy",
        );
        assert_eq!(word(&[later, deploy("success")]), "deployed"); // a later push's red
        assert_eq!(pr_state("OPEN", "", &[]).state, "open");
        assert_eq!(pr_state("CLOSED", "", &[]).state, "closed");
    }

    #[test]
    fn a_pr_page_names_its_repo_and_a_merge_is_followed_for_three_days() {
        assert_eq!(
            host_repo("https://github.example/acme/acme-invoices/pull/152"),
            "github.example/acme/acme-invoices"
        );
        assert_eq!(
            host_repo("https://github.example/acme/acme-invoices/issues/1"),
            ""
        );
        assert_eq!(host_repo("u"), "");
        let merged = clock::parse("2026-10-06T09:20:00Z").expect("a date") * 1000;
        assert!(followed("MERGED", MERGED, merged + 2 * 24 * 3600 * 1000));
        assert!(!followed("MERGED", MERGED, merged + 4 * 24 * 3600 * 1000));
        assert!(!followed("MERGED", "", merged) && !followed("OPEN", MERGED, merged));
    }
}
