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
