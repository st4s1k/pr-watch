use std::sync::atomic::{AtomicUsize, Ordering};

use prw_core::jira::ticket::Person;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_core::tokens::TokenPlace;
use prw_types::statedir::StateDir;

use super::JiraLogin;

fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

fn tested(
    site: &str,
    kept: Option<&str>,
    answer: Option<fn() -> Result<Person, Fail>>,
) -> (bool, String) {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "prw-jiralogin-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state_dir = StateDir::new(root.clone());
    if let Some(kept) = kept {
        std::fs::write(
            state_dir.config(),
            serde_json::json!({"jira_site": kept}).to_string(),
        )
        .unwrap();
    }
    let mut board = mock_board();
    match answer {
        Some(answer) => board
            .expect_test_login()
            .times(1)
            .returning(move |_, _, _| answer()),
        None => board.expect_test_login().never(),
    };
    let said = JiraLogin::test(&state_dir, &board, site, "a@b.test", "tok");
    let _ = std::fs::remove_dir_all(&root);
    said
}

fn asked(answer: fn() -> Result<Person, Fail>) -> (bool, String) {
    tested("https://acme.example", None, Some(answer))
}

#[test]
fn a_login_jira_takes_says_who_it_is() {
    assert_eq!(
        asked(|| Ok(Person {
            display_name: "Octo Reviewer".into(),
            email: "octo@example.test".into(),
            ..Person::default()
        })),
        (true, "Connected as Octo Reviewer".into())
    );
    assert_eq!(
        asked(|| Ok(Person {
            email: "octo@example.test".into(),
            ..Person::default()
        })),
        (true, "Connected as octo@example.test".into())
    );
    assert_eq!(
        asked(|| Ok(Person::default())),
        (true, "Connected as token works".into())
    );
}

#[test]
fn a_refused_login_names_its_code_and_says_to_use_the_work_email() {
    assert_eq!(
        asked(|| Err(Fail::Refused("Jira said HTTP 403 Forbidden".into()))),
        (
            false,
            "HTTP 403: Jira refused this email and token. Use your work email. A personal address fails even with a good token.".into()
        )
    );
    let (_, line) = asked(|| Err(Fail::Refused("Unauthorized".into())));
    assert!(line.starts_with("HTTP 401: Jira refused"), "{line}");
}

#[test]
fn a_site_where_no_jira_answers_says_to_write_only_its_address() {
    assert_eq!(
        asked(|| Err(Fail::Failed {
            status: Some(404),
            line: "Not Found".into()
        })),
        (
            false,
            "HTTP 404: no Jira answers at this Site. Write only its address, e.g. https://acme.atlassian.net.".into()
        )
    );
}

#[test]
fn any_other_failure_keeps_its_own_line() {
    assert_eq!(
        asked(|| Err(Fail::Failed {
            status: None,
            line: "no network".into()
        })),
        (false, "no network".into())
    );
}

#[test]
fn a_jira_that_could_not_be_built_says_why() {
    let fail = Fail::NoLogin("no Jira login saved".into());
    assert_eq!(
        JiraLogin::who(Err(&fail)),
        (false, "no Jira login saved".into())
    );
}

#[test]
fn a_site_that_is_not_https_is_refused_and_nothing_is_sent() {
    for site in ["http://jira.example", "jira.example", "ftp://x"] {
        let (ok, line) = tested(site, None, None);
        assert!(!ok, "{site}");
        assert_eq!(line, "The Jira site must start with https://", "{site}");
    }
    let (ok, line) = tested("", Some("http://kept.example"), None);
    assert!(!ok);
    assert_eq!(line, "The Jira site must start with https://");
}

#[test]
fn an_https_site_is_asked_once() {
    let said = tested(
        "https://acme.atlassian.net",
        None,
        Some(|| Ok(Person::default())),
    );
    assert_eq!(said, (true, "Connected as token works".into()));
}

#[test]
fn save_reports_where_the_jira_login_is_kept() {
    for place in [TokenPlace::Store, TokenPlace::File] {
        let mut board = mock_board();
        board
            .expect_save_login()
            .times(1)
            .returning(move |_, _| Ok(place));
        assert_eq!(
            JiraLogin::save(&board, "octo@example.test", "tok"),
            (true, place.saved_line())
        );
    }
}
