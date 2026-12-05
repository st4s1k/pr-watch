use super::opens_page;
use crate::world::{bash, limits, refused, world, KINDS};

fn rest(words: &[&str]) -> Vec<String> {
    words.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn a_read_with_web_opens_a_page_also_bundled_with_its_other_switch() {
    assert!(opens_page("pr view", &rest(&["7", "--web"])));
    assert!(opens_page("pr view", &rest(&["-w", "7"])));
    assert!(opens_page("pr view", &rest(&["7", "-cw"])));
    assert!(opens_page("run view", &rest(&["5", "-vw"])));
    assert!(!opens_page("pr view", &rest(&["7", "--json", "title"])));
}

#[test]
fn a_workflow_filter_of_the_run_list_is_not_a_page() {
    assert!(!opens_page("run list", &rest(&["-w", "ci"])));
    assert!(!opens_page("pr merge", &rest(&["7", "--web"])));
}

#[test]
fn a_plan_session_may_list_a_commits_ci_runs_and_not_rerun_one() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let list = bash(
        &s,
        &plan,
        &folder,
        "gh run list --commit 597d9eb8 --json conclusion",
    );
    assert_eq!(list.code, 0, "{}", list.err);
    assert!(refused(&bash(&s, &plan, &folder, "gh run rerun 12")));
}

#[test]
fn a_build_session_may_watch_a_ci_run_and_a_review_session_may_not() {
    let (s, folder) = world();
    let call = "gh run watch 1 -R github.example.com/acme/orders --exit-status";
    let build = limits("build", &folder, &[]);
    let watched = bash(&s, &build, &folder, call);
    assert_eq!(watched.code, 0, "{}", watched.err);
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(&s, &review, &folder, call)));
}

#[test]
fn a_plan_session_may_read_a_prs_diff_and_not_open_its_page() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let diff = bash(
        &s,
        &plan,
        &folder,
        "gh pr diff 221 -R github.example.com/acme/orders",
    );
    assert_eq!(diff.code, 0, "{}", diff.err);
    assert!(refused(&bash(&s, &plan, &folder, "gh pr diff 221 --web")));
}

#[test]
fn a_get_and_a_search_are_reads_and_every_other_gh_api_call_is_refused() {
    let (s, folder) = world();
    for kind in KINDS.iter().filter(|kind| **kind != "conflict") {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        for command in [
            "gh api repos/o/r/pulls",
            "gh api -X GET repos/o/r/pulls",
            "gh api -XGET repos/o/r/pulls",
            "gh api --method GET repos/o/r/pulls",
            "gh api --method=GET repos/o/r/pulls",
            "gh api -X get repos/o/r/pulls",
            "gh api -X GET repos/o/r/pulls -f per_page=5",
            "gh api --method GET search/code -F q=x",
            "gh api search/code -f q=x",
            "gh api search/issues -f q=repo:o/r",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        for command in [
            "gh api -X POST repos/o/r/merges",
            "gh api -XPOST repos/o/r/merges",
            "gh api --method POST repos/o/r/merges",
            "gh api --method=DELETE repos/o/r/git/refs/heads/x",
            "gh api -X PUT repos/o/r/pulls/1/merge",
            "gh api -X",
            "gh api --method",
            "gh api repos/o/r/issues -f title=x",
            "gh api repos/o/r/issues -F title=x",
            "gh api repos/o/r/issues -ftitle=x",
            "gh api repos/o/r/issues --field=title=x",
            "gh api --input body.json repos/o/r/issues",
            "gh api -X GET --input body.json repos/o/r/issues",
            "gh api search/code -X POST -f q=x",
            "gh api search/code --input body.json",
            "gh api graphql -f query=mutation{x}",
            "gh api -X GET graphql -f query=mutation{x}",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
    }
}
