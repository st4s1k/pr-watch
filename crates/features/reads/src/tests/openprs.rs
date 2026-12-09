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
            },
            OpenPr {
                number: PrNumber::new(9),
                title: "Fix a bug".into(),
                by: "bob".into(),
                head: "fix".into(),
            },
        ])
    });

    let text = OpenPrs {
        branches: &branches,
    }
    .text(&[orders()])
    .expect("the list");

    assert_eq!(
        text,
        "orders #7 · Add a door · ann · API-1-door\norders #9 · Fix a bug · bob · fix\n"
    );
}
