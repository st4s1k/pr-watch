use super::*;

fn repo(name: &str, start: i64, end: i64, calls: &[(i64, i64, u32)]) -> RepoRead {
    RepoRead {
        name: name.into(),
        start,
        end,
        error: None,
        skipped: None,
        network: false,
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
    let (_, _, step) = Reads(&repos).of();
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
    let (summary, lines, step) = Reads(&[repo("api", 1000, 4200, &[(1000, 4200, 1)]), failed]).of();
    assert_eq!(summary, "2 repos, 1 PRs");
    assert_eq!(lines[0]["text"], "api: 1 PR · 3.2 s");
    assert_eq!(
        lines[1],
        json!({"text": "web: failed: took too long", "amber": true})
    );
    assert_eq!(step["repos"][1]["calls"][0]["slow"], true);
    assert_eq!(step["repos"][1]["error"], "took too long");
}

#[test]
fn a_repo_skipped_for_a_wait_is_an_amber_line_and_does_not_count() {
    let mut skipped = repo("web", 1000, 2000, &[(1000, 2000, 1)]);
    skipped.skipped = Some("gh: HTTP 502".into());
    let (summary, lines, step) =
        Reads(&[repo("api", 1000, 2000, &[(1000, 2000, 1)]), skipped]).of();
    assert_eq!(summary, "2 repos, 1 PRs");
    assert_eq!(
        lines[1],
        json!({"text": "web: skipped: gh: HTTP 502", "amber": true})
    );
    assert_eq!(step["repos"][1]["skipped"], "gh: HTTP 502");
    assert!(step["repos"][1]["error"].is_null());
}
