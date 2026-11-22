use super::Seen;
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
    assert_eq!(
        Seen::answer(&list, &raw),
        json!([
            {"repo": "o/api", "private": false, "watched": true},
            {"repo": "o/Secret", "private": true, "watched": false},
            {"repo": "o/new", "private": false, "watched": false},
        ])
    );
}

#[test]
fn the_answer_with_no_repos_key_marks_none() {
    let answer = Seen::answer(&[seen("o/api", false)], &json!({}));
    assert_eq!(answer[0]["watched"], json!(false));
}
