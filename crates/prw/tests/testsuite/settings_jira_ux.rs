//! Settings › Jira after its ux-check (2026-11-12): the page's Save keeps a typed Work email and API token in their
//! boxes and says they are not saved yet (`jiralogin::typed`), and Test names what to check: the Site at 404, the
//! email and token at 401.
use crate::common;

use std::fs;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn started(config: &str) -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(config);
    // the page's Save asks gh for the login and each repo
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    (s, server)
}

fn config(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
}

#[test]
fn the_pages_save_keeps_a_typed_login_and_says_it_is_not_saved() {
    let (s, server) = started(CONFIG);
    let login = [("jira_email", "octo@work.test"), ("jira_token", "tok-1")];
    let reply = server.form(
        "/settings/jira/save",
        &[
            ("jira_site", "https://acme.atlassian.net"),
            login[0],
            login[1],
        ],
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert!(
        reply.body.contains(r#"value="octo@work.test""#),
        "{}",
        reply.body
    );
    assert!(reply.body.contains(r#"value="tok-1""#), "{}", reply.body);
    assert!(
        reply
            .body
            .contains("Saved. Work email and API token are not saved yet."),
        "{}",
        reply.body
    );
    // the Site is saved, so no change waits; the login is the token's own Save's
    assert!(!reply.body.contains(r#"id="save-jira""#), "{}", reply.body);
    assert_eq!(config(&s)["jira_site"], "https://acme.atlassian.net");
    assert!(!s.home().join(".config/jira/credentials").exists());

    // a refused save keeps them too
    let reply = server.form(
        "/settings/jira/save",
        &[("jira_site", "acme"), login[0], login[1]],
    );
    assert!(!reply.body.contains("Saved."), "{}", reply.body);
    assert!(reply.body.contains(r#"value="tok-1""#), "{}", reply.body);
    assert!(
        reply.body.contains(r#"value="octo@work.test""#),
        "{}",
        reply.body
    );
    assert_eq!(config(&s)["jira_site"], "https://acme.atlassian.net");
    server.stop();
}

#[test]
fn a_save_with_the_saved_email_and_no_token_says_only_saved() {
    let (s, server) = started(CONFIG);
    let kept = s.home().join(".config/jira/credentials");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, "JIRA_EMAIL=octo@work.test\nJIRA_TOKEN=tok-1\n").unwrap();
    let reply = server.form(
        "/settings/jira/save",
        &[
            ("jira_site", "https://acme.atlassian.net"),
            ("jira_email", "octo@work.test"),
            ("jira_token", ""),
        ],
    );
    assert!(
        reply.body.contains(r#"role="status">Saved.</span>"#),
        "{}",
        reply.body
    );
    assert!(
        reply.body.contains(r#"name="jira_token" value="""#),
        "{}",
        reply.body
    );
    server.stop();
}

#[test]
fn a_test_names_the_site_at_404_and_the_token_at_401() {
    let nowhere = FakeJira::start(&[]);
    let refusing = FakeJira::start(&[(
        "GET /rest/api/3/myself",
        r#"401 {"errorMessages": ["Unauthorized"]}"#,
    )]);
    let (_s, server) = started(CONFIG);
    let test = |site: &str| {
        server
            .form(
                "/settings/jira/test",
                &[
                    ("jira_site", site),
                    ("jira_email", "octo@work.test"),
                    ("jira_token", "tok-1"),
                ],
            )
            .body
    };
    let said = test(&nowhere.url);
    assert!(
        said.contains("HTTP 404: no Jira answers at this Site"),
        "{said}"
    );
    let said = test(&refusing.url);
    assert!(
        said.contains("HTTP 401: Jira refused this email and token"),
        "{said}"
    );
    server.stop();
}
