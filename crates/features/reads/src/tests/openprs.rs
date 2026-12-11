use prw_core::githost::MockGitHost;
use prw_core::githost::OpenPr;
use prw_types::settings::Repo;
use prw_types::PrNumber;

use super::OpenPrs;

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

#[test]
fn each_open_pr_is_one_line_with_its_repo_number_title_author_and_branch() {
    let mut branches = MockGitHost::new();
    branches.expect_open_prs().returning(|_| {
        Ok(vec![
            OpenPr {
                number: PrNumber::new(7),
                title: "Add a door".into(),
                by: "ann".into(),
                head: "API-1-door".into(),
                ..OpenPr::default()
            },
            OpenPr {
                number: PrNumber::new(9),
                title: "Fix a bug".into(),
                by: "bob".into(),
                head: "fix".into(),
                ..OpenPr::default()
            },
        ])
    });

    let text = OpenPrs {
        branches: &branches,
    }
    .text_for(&[orders()], None, None)
    .expect("the list");

    assert_eq!(
        text,
        "orders #7 · Add a door · ann · API-1-door\norders #9 · Fix a bug · bob · fix\n"
    );
}

#[test]
fn search_prs_uses_state_and_search_and_formats_base_and_state() {
    let mut branches = MockGitHost::new();
    branches
        .expect_search_prs()
        .withf(|_, state, search| state == "merged" && search.as_deref() == Some("PRJ-1"))
        .returning(|_, _, _| {
            Ok(vec![OpenPr {
                number: PrNumber::new(12),
                title: "Part".into(),
                by: "ann".into(),
                head: "PRJ-1".into(),
                base: "release".into(),
                state: "MERGED".into(),
            }])
        });
    let text = OpenPrs {
        branches: &branches,
    }
    .text_for(&[orders()], Some("merged"), Some("PRJ-1"))
    .expect("the list");
    assert_eq!(text, "orders #12 · Part · ann · PRJ-1 → release · MERGED\n");
}
