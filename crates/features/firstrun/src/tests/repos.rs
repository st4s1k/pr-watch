use super::Seen;
use mockall::predicate::eq;
use prw_core::account::MockAccount;
use prw_core::githost::VisibleRepo;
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
        .returning(|_| {
            Ok(vec![
                VisibleRepo {
                    repo: "o/api".into(),
                    private: false,
                },
                VisibleRepo {
                    repo: "o/secret".into(),
                    private: true,
                },
            ])
        });

    let seen = Seen::of_host(&account, "git.example.test").expect("the list");

    let found: Vec<(&str, bool)> = seen
        .iter()
        .map(|one| (one.repo.as_str(), one.private))
        .collect();
    assert_eq!(found, [("o/api", false), ("o/secret", true)]);
}
