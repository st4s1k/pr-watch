use super::*;

#[test]
fn secrets_are_blanked_wherever_they_sit() {
    let github = "ghp_abcdefghijklmnopqrstuvwx";
    let github_oauth = "gho_abcdefghijklmnopqrstuvwx";
    let github_pat = "github_pat_abcdefghijklmnopqrstuvwx";
    let slack = "xoxb-abcdefghijkl";
    let atlassian = "ATATT3xFfGF0aBcDeFgHiJkLmNoPqR==";
    let anthropic = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz";
    let google = "AIzaSyAbCdEfGhIjKlMnOpQrStUvWxYz0123456";
    let url_token = "tok987654321";

    for (text, hidden) in [
        (format!("the token {github} was refused"), vec![github]),
        (format!("oauth {github_oauth} failed"), vec![github_oauth]),
        (format!("pat {github_pat} failed"), vec![github_pat]),
        (format!("slack {slack} failed"), vec![slack]),
        (
            "Authorization: token abcd1234".to_string(),
            vec!["abcd1234"],
        ),
        (
            "Authorization: Bearer abcdefghijklmnop".to_string(),
            vec!["abcdefghijklmnop"],
        ),
        (
            "clone https://me:hunter2@host.test/repo".to_string(),
            vec!["hunter2"],
        ),
        (
            "GET /x?access_token=abc123&page=2".to_string(),
            vec!["abc123"],
        ),
        ("GET /x?token=abc123".to_string(), vec!["abc123"]),
        ("GH_TOKEN=abc123".to_string(), vec!["abc123"]),
        (r#"{"password": "abc123"}"#.to_string(), vec!["abc123"]),
        (format!("jira said {atlassian} failed"), vec![atlassian]),
        (format!("key {anthropic} refused"), vec![anthropic]),
        (format!("key={google}"), vec![google]),
        (
            format!("clone https://{url_token}@host.example/org/repo.git"),
            vec![url_token],
        ),
        (
            r#"{"token":"aaaa","password":"bbbb"}"#.to_string(),
            vec!["aaaa", "bbbb"],
        ),
        (
            r#"{"ok":true,"token":"aaaa","password":"bbbb"}"#.to_string(),
            vec!["aaaa", "bbbb"],
        ),
    ] {
        let said = Redact(&text).text();
        assert!(said.contains(Redact::BLANK), "{text} -> {said}");
        assert!(!said.contains("<<secret>>"), "{text} -> {said}");
        for secret in hidden {
            assert!(!said.contains(secret), "{text} -> {said}");
        }
    }

    assert_eq!(
        Redact(r#"{"token":"aaaa","password":"bbbb"}"#).text(),
        r#"{"token":"<secret>","password":"<secret>"}"#
    );
    assert_eq!(
        Redact(r#"{"ok":true,"token":"aaaa","password":"bbbb"}"#).text(),
        r#"{"ok":true,"token":"<secret>","password":"<secret>"}"#
    );
    assert_eq!(
        Redact("jira said ATATT3xFfGF0aBcDeFgHiJkLmNoPqR== failed").text(),
        "jira said <secret> failed"
    );
    assert_eq!(
        Redact("clone https://tok987654321@host.example/org/repo.git").text(),
        "clone https://<secret>@host.example/org/repo.git"
    );

    for plain in [
        "the push of orders failed",
        "commit 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b",
        "https://host.example/org/repo/pull/42",
        "https://host.example/path?a=b@c",
    ] {
        assert_eq!(Redact(plain).text(), plain);
    }
}

#[test]
fn a_secret_that_ends_in_a_letter_of_more_than_one_byte_is_blanked() {
    assert_eq!(
        Redact("password: \u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}").text(),
        "password: <secret>"
    );
}

#[test]
fn a_token_after_a_token_start_that_is_too_short_is_still_blanked() {
    assert_eq!(
        Redact("ghp_**ghp_abcdefghijklmnopqrstuvwx").text(),
        "ghp_**<secret>"
    );
}
