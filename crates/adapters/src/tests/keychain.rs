use serde_json::json;

use super::Keychain;

#[test]
fn a_saved_token_never_shows_in_argv() {
    let s = testkit::Sandbox::answering(&json!([]));

    Keychain::put("ghe.example.com", "s3cret-token").expect("saved");

    assert_eq!(
        Keychain::get("ghe.example.com").as_deref(),
        Some("s3cret-token")
    );
    let calls = s.security_calls();
    assert_eq!(calls[0], ["-i"]);
    for call in calls {
        assert!(!call.join(" ").contains("s3cret-token"), "{call:?}");
    }
    assert!(s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn a_host_without_an_item_has_no_token() {
    let _s = testkit::Sandbox::answering(&json!([]));

    assert_eq!(Keychain::get("nowhere.example.com"), None);
}

#[test]
fn an_empty_host_is_github_com() {
    let _s = testkit::Sandbox::answering(&json!([]));

    assert_eq!(Keychain::get("").as_deref(), Some(testkit::TOKEN));
}

fn reads(s: &testkit::Sandbox) -> usize {
    s.security_calls()
        .iter()
        .filter(|call| {
            call.first()
                .is_some_and(|word| word == "find-generic-password")
        })
        .count()
}

#[test]
fn ten_gets_of_one_host_inside_a_minute_start_the_program_once() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");

    for _ in 0..10 {
        assert_eq!(Keychain::get("github.com").as_deref(), Some(testkit::TOKEN));
    }

    assert_eq!(reads(&s), 1);
}

#[test]
fn a_get_after_a_put_gives_the_new_token_without_a_read() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(Keychain::get("github.com").as_deref(), Some(testkit::TOKEN));

    Keychain::put("github.com", "made-up-new-token").expect("saved");

    assert_eq!(
        Keychain::get("github.com").as_deref(),
        Some("made-up-new-token")
    );
    assert_eq!(reads(&s), 1);
}

#[test]
fn a_copy_older_than_a_minute_is_read_again() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(Keychain::get("github.com").as_deref(), Some(testkit::TOKEN));
    s.github_token("github.com", Some("made-up-rotated-token"));

    std::env::set_var("PRW_NOW", "2026-12-19T10:00:59Z");
    assert_eq!(Keychain::get("github.com").as_deref(), Some(testkit::TOKEN));
    std::env::set_var("PRW_NOW", "2026-12-19T10:01:00Z");
    assert_eq!(
        Keychain::get("github.com").as_deref(),
        Some("made-up-rotated-token")
    );

    assert_eq!(reads(&s), 2);
}

#[test]
fn two_hosts_keep_two_copies() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    s.github_token("ghe.example.com", Some("made-up-ghe-token"));

    for _ in 0..3 {
        assert_eq!(Keychain::get("github.com").as_deref(), Some(testkit::TOKEN));
        assert_eq!(
            Keychain::get("ghe.example.com").as_deref(),
            Some("made-up-ghe-token")
        );
    }

    assert_eq!(reads(&s), 2);
}

#[test]
fn a_missing_token_is_asked_again_next_time() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");

    assert_eq!(Keychain::get("late.example.com"), None);
    s.github_token("late.example.com", Some("made-up-late-token"));

    assert_eq!(
        Keychain::get("late.example.com").as_deref(),
        Some("made-up-late-token")
    );
    assert_eq!(reads(&s), 2);
}

#[test]
fn forget_deletes_the_item_and_clears_its_cached_copy() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    Keychain::put("ghe.example.com", "s3cret-token").expect("saved");
    assert_eq!(
        Keychain::get("ghe.example.com").as_deref(),
        Some("s3cret-token")
    );

    Keychain::forget("ghe.example.com").expect("forgot");

    let deletes: Vec<Vec<String>> = s
        .security_calls()
        .into_iter()
        .filter(|call| call.first().is_some_and(|w| w == "delete-generic-password"))
        .collect();
    assert_eq!(
        deletes,
        vec![vec![
            "delete-generic-password".to_string(),
            "-s".into(),
            "pr-watch-github".into(),
            "-a".into(),
            "ghe.example.com".into(),
        ]]
    );
    assert!(!s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
    assert_eq!(Keychain::get("ghe.example.com"), None);
}

#[test]
fn forget_of_a_missing_item_succeeds() {
    let _s = testkit::Sandbox::answering(&json!([]));

    Keychain::forget("absent.example.com").expect("missing item is done");
}

#[test]
fn forget_reports_a_keychain_error() {
    let _s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("FAKE_SECURITY_FAIL", "keychain locked");
    let result = Keychain::forget("github.com");
    std::env::remove_var("FAKE_SECURITY_FAIL");

    let err = result.expect_err("error must not be hidden");
    assert!(err.to_string().contains("keychain locked"), "{err}");
}
