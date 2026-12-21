use prw_adapters::github::GithubApi;
use prw_core::githost::{GitHost, SignInRefused};
use prw_core::tokens::TokenPlace;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

fn user(status: u16, scopes: Option<&str>, body: &Value) -> String {
    let headers = scopes.map_or(json!({}), |scopes| json!({"X-OAuth-Scopes": scopes}));
    json!({"answers": [
        {"call": "GET user", "status": status, "headers": headers, "body": body}
    ]})
    .to_string()
}

fn github() -> GithubApi {
    GithubApi::new()
}

#[test]
fn a_good_token_lands_in_the_hosts_keychain_item() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(
        200,
        Some("repo, read:org, workflow"),
        &json!({"login": "ann"}),
    ));

    let login = github()
        .sign_in("ghe.example.com", "token-1")
        .expect("signed in");

    assert_eq!(login.as_str(), "ann");
    assert_eq!(
        s.github_tokens()["pr-watch-github/ghe.example.com"],
        "token-1"
    );
    assert_eq!(s.github_seen(), ["GET user"]);
}

#[test]
fn a_refused_token_saves_nothing() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(401, None, &json!({"message": "Bad credentials"})));

    let refused = github().sign_in("ghe.example.com", "token-1");

    assert_eq!(refused, Err(SignInRefused::Refused));
    assert!(!s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn a_token_without_workflow_names_it() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(200, Some("repo, read:org"), &json!({"login": "ann"})));

    let refused = github().sign_in("ghe.example.com", "token-1");

    assert_eq!(refused, Err(SignInRefused::Lacks(vec!["workflow".into()])));
    assert!(!s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn an_org_admin_scope_meets_read_org() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(
        200,
        Some("repo, admin:org, workflow"),
        &json!({"login": "ann"}),
    ));

    assert!(github().sign_in("ghe.example.com", "token-1").is_ok());
    assert!(s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn a_token_without_a_scopes_header_is_taken() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(200, None, &json!({"login": "ann"})));

    assert!(github().sign_in("ghe.example.com", "token-1").is_ok());
    assert!(s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn a_host_that_does_not_answer_says_so_and_saves_nothing() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_TIME_SCALE", "1000");
    s.world(&json!({"answers": [{"call": "GET user", "drop": true}]}).to_string());

    let refused = github().sign_in("ghe.example.com", "token-1");

    assert!(
        matches!(refused, Err(SignInRefused::Unreached(_))),
        "{refused:?}"
    );
    assert!(!s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
    assert_eq!(
        s.github_seen()
            .iter()
            .filter(|line| *line == "GET user")
            .count(),
        4
    );
}

#[test]
fn a_host_that_answers_with_an_error_is_not_unreached() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(500, None, &json!({"message": "Server Error"})));

    let refused = github().sign_in("ghe.example.com", "token-1");

    assert!(
        matches!(&refused, Err(SignInRefused::Unsaved(why)) if why.contains("500")),
        "{refused:?}"
    );
    assert_ne!(
        s.github_tokens().get("pr-watch-github/ghe.example.com"),
        Some(&json!("token-1"))
    );
}

#[test]
fn an_answer_without_a_login_is_not_unreached() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(200, None, &json!({"name": "ann"})));

    let refused = github().sign_in("ghe.example.com", "token-1");

    assert!(
        matches!(&refused, Err(SignInRefused::Unsaved(why)) if why.contains("who the token is")),
        "{refused:?}"
    );
}

#[test]
fn a_token_github_refuses_later_is_no_login() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(401, None, &json!({"message": "Bad credentials"})));

    assert_eq!(github().quick_login("github.com").expect("an answer"), None);
    assert!(!github().signed_in("github.com"));
}

#[test]
fn the_login_and_the_signed_in_read_use_the_hosts_token() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(200, None, &json!({"login": "ann"})));

    let login = github().quick_login("github.com").expect("an answer");

    assert_eq!(login.as_ref().map(prw_types::GitLogin::as_str), Some("ann"));
    assert!(github().signed_in("github.com"));
    assert_eq!(s.github_seen(), ["GET user", "GET user"]);
}

#[test]
fn the_token_page_asks_three_scopes_and_the_macs_name() {
    let _s = testkit::Sandbox::answering(&json!([]));

    let page = github().token_page("ghe.example.com", "Ann's MacBook");

    assert_eq!(
        page,
        "https://ghe.example.com/settings/tokens/new?scopes=repo,read:org,workflow&description=Ann%27s%20MacBook"
    );
    assert!(!page.to_lowercase().contains("pr watch"));
}

#[test]
fn sign_in_saves_to_private_file_when_the_password_store_fails() {
    let s = testkit::Sandbox::answering(&json!([]));
    s.world(&user(
        200,
        Some("repo, read:org, workflow"),
        &json!({"login": "ann"}),
    ));
    let state_dir = StateDir::new(s.state());
    let api = GithubApi::in_dir(&state_dir);
    std::env::set_var("FAKE_SECURITY_FAIL", "No default store has been set");
    let login = api.sign_in("ghe.example.com", "token-fallback");
    std::env::remove_var("FAKE_SECURITY_FAIL");

    assert_eq!(login.expect("signed in").as_str(), "ann");
    let raw = std::fs::read_to_string(state_dir.tokens().join("ghe.example.com")).unwrap();
    let stored: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(stored["account"], "ghe.example.com");
    assert_eq!(stored["value"], "token-fallback");
    assert_eq!(api.token_place("ghe.example.com"), TokenPlace::File);
    assert_eq!(
        api.credential("ghe.example.com").as_deref(),
        Some("token-fallback")
    );
}
