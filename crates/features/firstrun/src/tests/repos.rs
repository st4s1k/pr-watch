use super::{Seen, Worked};
use mockall::predicate::eq;
use prw_core::account::MockAccount;
use serde_json::json;

fn seen(repo: &str, private: bool) -> Seen {
    Seen {
        repo: repo.into(),
        private,
    }
}

#[test]
fn the_answer_marks_the_watched_repos() {
    let list = [
        seen("o/api", false),
        seen("o/Secret", true),
        seen("o/new", false),
    ];
    let raw = json!({"repos": [{"repo": "O/API"}, {"repo": "other/x"}]});
    let answer = Seen::answer(&list, &raw);
    let marks: Vec<_> = answer
        .as_array()
        .expect("a list")
        .iter()
        .map(|one| json!([one["repo"], one["private"], one["watched"]]))
        .collect();
    assert_eq!(
        json!(marks),
        json!([
            ["o/api", false, true],
            ["o/Secret", true, false],
            ["o/new", false, false],
        ])
    );
}

#[test]
fn the_answer_gives_each_repo_its_clone_folder() {
    let clone = std::env::temp_dir().join(format!("prw-seen-clone-{}", std::process::id()));
    std::fs::create_dir_all(&clone).expect("a clone folder");
    let raw = json!({"repos": [
        {"repo": "O/API", "folder": clone},
        {"repo": "o/gone", "folder": clone.join("nowhere")},
    ]});
    let answer = Seen::answer(&[seen("o/api", false), seen("o/gone", false)], &raw);
    assert_eq!(answer[0]["folder"], json!(clone));
    assert_eq!(answer[1]["folder"], json!(""));
}

#[test]
fn the_answer_with_no_repos_key_marks_none() {
    let answer = Seen::answer(&[seen("o/api", false)], &json!({}));
    assert_eq!(answer[0]["watched"], json!(false));
}

#[test]
fn the_repos_you_see_come_from_the_accounts_list() {
    let mut account = MockAccount::new();
    account
        .expect_visible()
        .with(eq("git.example.test"))
        .returning(|_| Ok("o/api\tfalse\no/secret\ttrue\n".to_string()));

    let seen = Seen::of_host(&account, "git.example.test").expect("the list");

    let found: Vec<(&str, bool)> = seen
        .iter()
        .map(|one| (one.repo.as_str(), one.private))
        .collect();
    assert_eq!(found, [("o/api", false), ("o/secret", true)]);
}

#[test]
fn the_repos_you_worked_in_come_from_your_two_searches_busiest_first() {
    let now = 1_792_490_400;
    let since = prw_types::clock::day(now - 90 * 86_400);
    let line = |repo: &str, date: &str| format!("https://x/repos/{repo}\t{date}T00:00:00Z\n");
    let opened = line("o/api", &since) + &line("o/web", &since) + &line("o/old", "2001-01-01");
    let reviewed = line("o/web", &since);
    let mut account = MockAccount::new();
    account
        .expect_searched()
        .withf(|_, query, fields| query.starts_with("is:pr author:@me") && fields == ["created_at"])
        .returning(move |_, _, _| Ok(opened.clone()));
    account
        .expect_searched()
        .withf(|_, query, fields| {
            query.starts_with("is:pr reviewed-by:@me") && fields == ["updated_at"]
        })
        .returning(move |_, _, _| Ok(reviewed.clone()));

    let worked = Worked::of_host(&account, "github.com", now).expect("the list");

    let found: Vec<(String, String)> = worked
        .iter()
        .map(|one| (one.repo.clone(), one.why()))
        .collect();
    assert_eq!(
        found,
        [
            ("o/web".to_string(), "1 PR · 1 review".to_string()),
            ("o/api".to_string(), "1 PR".to_string()),
        ]
    );
}
