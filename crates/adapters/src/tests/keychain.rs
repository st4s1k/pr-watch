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
