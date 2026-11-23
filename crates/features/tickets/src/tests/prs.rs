use super::*;

fn pr(repo: &str, merged: bool, closed: bool) -> Pr {
    Pr {
        repo: repo.into(),
        number: "1".into(),
        merged,
        closed,
    }
}

#[test]
fn an_open_pr_counts_and_a_merged_one_only_when_it_changed_code() {
    let prs = [
        pr("open", false, false),
        pr("docs", true, false),
        pr("code", true, false),
        pr("shut", false, true),
    ];
    assert_eq!(
        Pr::repos_of(prs.iter(), |pr| pr.repo == "code"),
        ["open", "code"]
    );
}
